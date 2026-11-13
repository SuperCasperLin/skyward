use abootimg_oxide::{binrw::io::Cursor, Header, HeaderV0, HeaderV0Versioned, HeaderV3};
use anyhow::{anyhow, Context, Result};
use sha1::Sha1;
use sha2::Sha256;
use std::fs;
use std::path::Path;

const PAGE: usize = 4096;

/// A boot image with header version 0 to 4 (`boot`, `init_boot`,
/// `recovery`) split into its header and sections. Version 0 to 2 images
/// carry the page size in the header and a second bootloader, a recovery
/// DTBO and, in version 2, a DTB beside the kernel and the ramdisk; version
/// 3 and 4 images are 4096-byte paged with no second bootloader.
pub struct BootImage {
    pub header: Header,
    pub kernel: Vec<u8>,
    pub ramdisk: Vec<u8>,
    /// The second bootloader, empty on header versions 3 and 4.
    pub second: Vec<u8>,
    /// The recovery DTBO, which header versions 1 and 2 carry in the image
    /// itself and which a `dtbo` partition carries otherwise.
    pub recovery_dtbo: Vec<u8>,
    /// Where the recovery DTBO rode in the stock image, from the image's
    /// own beginning. Zero when the image carries none. The bootloader of
    /// the older generations finds the device tree table that rides as the
    /// DTBO where it was, not where the header's arithmetic now puts it,
    /// so it keeps that absolute place.
    pub recovery_dtbo_offset: usize,
    /// The DTB, which only header version 2 carries in the image itself.
    pub dtb: Option<Vec<u8>>,
    /// What the image carries after the parts the header describes: on
    /// phones of the older generations, the device tree table their
    /// bootloader reads to pick the device tree for the kernel, which no
    /// header field names and no header size covers. Lost, the bootloader
    /// refuses the image; moved, it refuses it too — the table is found
    /// where it was in the stock image, so it keeps that absolute place:
    /// the parts' region is zero-padded back out to where it rode, and
    /// only if the parts outgrow that place does it ride behind them.
    pub trailing: Vec<u8>,
    /// Where `trailing` rode in the stock image, from the image's own
    /// beginning. Zero when the image carries nothing behind its parts.
    pub trailing_offset: usize,
}

/// Where the image ends, as the footer at a partition image's end says: the
/// original image size the footer was written for, which covers what the
/// header describes and whatever rides behind it. Images without a footer
/// end where the bytes do.
fn image_size(bytes: &[u8]) -> usize {
    if bytes.len() >= 64 && bytes[bytes.len() - 64..bytes.len() - 60] == *b"AVBf" {
        let original = u64::from_be_bytes(bytes[bytes.len() - 52..bytes.len() - 44].try_into().expect("eight bytes"));
        usize::try_from(original).unwrap_or(bytes.len()).min(bytes.len()).max(0)
    } else {
        bytes.len()
    }
}

fn section(bytes: &[u8], at: usize, len: u32, what: &str) -> Result<Vec<u8>> {
    let end = at + len as usize;
    bytes.get(at..end).map(<[u8]>::to_vec).ok_or_else(|| anyhow!("{what} runs past the end of the image"))
}

impl BootImage {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;
        BootImage::parse(&bytes).with_context(|| format!("read {}", path.display()))
    }

    /// The image `bytes` hold, as a partition holds it: the image, then
    /// whatever fills the partition after it.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let header = Header::parse(&mut Cursor::new(bytes)).context("header")?;
        match header {
            Header::V3(h) => {
                let kernel = section(bytes, HeaderV3::kernel_position(), h.kernel_size, "kernel")?;
                let ramdisk = section(bytes, h.ramdisk_position(), h.ramdisk_size, "ramdisk")?;
                Ok(Self { header: Header::V3(h), kernel, ramdisk, second: Vec::new(), recovery_dtbo: Vec::new(), recovery_dtbo_offset: 0, dtb: None, trailing: Vec::new(), trailing_offset: 0 })
            }
            Header::V0(h) => {
                let kernel = section(bytes, h.kernel_position(), h.kernel_size, "kernel")?;
                let ramdisk = section(bytes, h.ramdisk_position(), h.ramdisk_size, "ramdisk")?;
                let second = section(bytes, h.second_bootloader_position(), h.second_bootloader_size, "second bootloader")?;
                let recovery_dtbo = match &h.versioned {
                    HeaderV0Versioned::V0 => Vec::new(),
                    HeaderV0Versioned::V1 { recovery_dtbo_size, .. } | HeaderV0Versioned::V2 { recovery_dtbo_size, .. } => {
                        section(bytes, h.recovery_dtbo_position(), *recovery_dtbo_size, "recovery dtbo")?
                    }
                };
                let dtb = match &h.versioned {
                    HeaderV0Versioned::V2 { dtb_size, .. } => {
                        Some(section(bytes, h.dtb_position().expect("a version 2 header knows its dtb"), *dtb_size, "dtb")?)
                    }
                    _ => None,
                };
                // Everything after the parts the header describes: the
                // device tree table and whatever else the image carries
                // that no header field names, up to where the image ends.
                let described = h.boot_image_size();
                let end = image_size(bytes);
                let trailing = if end > described {
                    section(bytes, described, (end - described).min(u32::MAX as usize) as u32, "what rides behind the parts")?
                } else {
                    Vec::new()
                };
                let recovery_dtbo_offset = if recovery_dtbo.is_empty() { 0 } else { h.recovery_dtbo_position() };
                let trailing_offset = if trailing.is_empty() { 0 } else { described };
                Ok(Self { header: Header::V0(h), kernel, ramdisk, second, recovery_dtbo, recovery_dtbo_offset, dtb, trailing, trailing_offset })
            }
        }
    }

    /// The image with sizes taken from its parts. A version 4 header keeps
    /// its version but carries no boot signature; unlocked bootloaders do
    /// not ask for one. A version 0 to 2 header keeps its version, load
    /// addresses and page size, and its digest of the parts is made anew,
    /// by the algorithm the digest it carried was made by.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        match &self.header {
            Header::V3(h) => {
                let mut header = h.clone();
                header.kernel_size = u32::try_from(self.kernel.len()).context("kernel size")?;
                header.ramdisk_size = u32::try_from(self.ramdisk.len()).context("ramdisk size")?;
                header.v4_signature_size = header.v4_signature_size.map(|_| 0);
                let mut out = Vec::new();
                Header::V3(header).write(&mut out).context("write header")?;
                pad(&mut out);
                out.extend_from_slice(&self.kernel);
                pad(&mut out);
                out.extend_from_slice(&self.ramdisk);
                pad(&mut out);
                Ok(out)
            }
            Header::V0(h) => {
                let mut h = h.clone();
                h.kernel_size = u32::try_from(self.kernel.len()).context("kernel size")?;
                h.ramdisk_size = u32::try_from(self.ramdisk.len()).context("ramdisk size")?;
                h.second_bootloader_size = u32::try_from(self.second.len()).context("second bootloader size")?;
                let dtbo_size = u32::try_from(self.recovery_dtbo.len()).context("recovery dtbo size")?;
                let dtb_size = self.dtb.as_ref().map(|d| u32::try_from(d.len()).context("dtb size")).transpose()?;
                h.versioned = match h.versioned {
                    HeaderV0Versioned::V0 => HeaderV0Versioned::V0,
                    HeaderV0Versioned::V1 { recovery_dtbo_addr, .. } => HeaderV0Versioned::V1 {
                        recovery_dtbo_size: dtbo_size,
                        recovery_dtbo_addr,
                    },
                    HeaderV0Versioned::V2 { recovery_dtbo_addr, dtb_addr, .. } => HeaderV0Versioned::V2 {
                        recovery_dtbo_size: dtbo_size,
                        recovery_dtbo_addr,
                        dtb_size: dtb_size.unwrap_or(0),
                        dtb_addr,
                    },
                };
                // The bootloader reads the header's digest of the parts. A
                // digest of twenty bytes followed by twelve zeroes was made
                // by SHA-1, one that fills all thirty-two by SHA-256; the
                // digest covers each part and then its length as a
                // little-endian 32-bit number, whatever the version, so the
                // parts a version does not carry hash in as empty.
                let sha1 = h.hash_digest[20..].iter().all(|b| *b == 0);
                let (kernel, ramdisk, second, recovery_dtbo, dtb) =
                    (&self.kernel[..], &self.ramdisk[..], &self.second[..], &self.recovery_dtbo[..], self.dtb.as_deref().unwrap_or(&[]));
                h.hash_digest = if sha1 {
                    HeaderV0::compute_hash_digest::<_, Sha1>(Some(&mut &kernel[..]), Some(&mut &ramdisk[..]), Some(&mut &second[..]), Some(&mut &recovery_dtbo[..]), Some(&mut &dtb[..]))?
                } else {
                    HeaderV0::compute_hash_digest::<_, Sha256>(Some(&mut &kernel[..]), Some(&mut &ramdisk[..]), Some(&mut &second[..]), Some(&mut &recovery_dtbo[..]), Some(&mut &dtb[..]))?
                };
                let mut out = Vec::new();
                Header::V0(h.clone()).write(&mut out).context("write header")?;
                out.resize(h.kernel_position(), 0);
                out.extend_from_slice(&self.kernel);
                out.resize(h.ramdisk_position(), 0);
                out.extend_from_slice(&self.ramdisk);
                out.resize(h.second_bootloader_position(), 0);
                out.extend_from_slice(&self.second);
                // The DTBO keeps its place in the same way the table
                // behind the parts does: the bootloader of the older
                // generations reads the device tree table that rides as
                // the DTBO where it was in the stock image, whatever the
                // header's arithmetic says now, so the room the parts
                // left is padded out to that place.
                let at = h.recovery_dtbo_position().max(self.recovery_dtbo_offset);
                out.resize(at, 0);
                out.extend_from_slice(&self.recovery_dtbo);
                if let (Some(at), Some(dtb)) = (h.dtb_position(), &self.dtb) {
                    out.resize(at.max(self.recovery_dtbo_offset + self.recovery_dtbo.len()), 0);
                    out.extend_from_slice(dtb);
                }
                // What rides behind the parts keeps its place in the same
                // way, and what the parts leave behind is filled with
                // zeroes.
                let at = out.len().max(h.boot_image_size()).max(self.trailing_offset);
                out.resize(at, 0);
                out.extend_from_slice(&self.trailing);
                Ok(out)
            }
        }
    }
}

fn pad(out: &mut Vec<u8>) {
    out.resize(out.len().div_ceil(PAGE) * PAGE, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version 1 image in the shape the phone's recovery has: a 4096-byte
    /// page, a kernel and a ramdisk, no second bootloader, no recovery DTBO.
    fn version1_image() -> BootImage {
        BootImage {
            header: Header::V0(HeaderV0 {
                kernel_size: 0,
                kernel_addr: 0x00008000,
                ramdisk_size: 0,
                ramdisk_addr: 0x01000000,
                second_bootloader_size: 0,
                second_bootloader_addr: 0x00f00000,
                tags_addr: 0x00000100,
                page_size: 4096,
                osversionpatch: abootimg_oxide::OsVersionPatch(0),
                board_name: *b"cepheus\0\0\0\0\0\0\0\0\0",
                hash_digest: [0; 32],
                cmdline: Box::new([0; 512 + 1024]),
                versioned: HeaderV0Versioned::V1 { recovery_dtbo_size: 0, recovery_dtbo_addr: 0 },
            }),
            kernel: vec![7; 5000],
            ramdisk: vec![9; 30],
            second: Vec::new(),
            recovery_dtbo: Vec::new(),
            recovery_dtbo_offset: 0,
            dtb: None,
            trailing: Vec::new(),
            trailing_offset: 0,
        }
    }

    #[test]
    fn a_version1_image_round_trips_with_its_sections_where_the_header_points() {
        let bytes = version1_image().to_bytes().unwrap();
        let back = BootImage::parse(&bytes).unwrap();
        assert_eq!(back.header.header_version(), 1);
        assert_eq!(back.kernel, vec![7; 5000]);
        assert_eq!(back.ramdisk, vec![9; 30]);
        assert!(back.second.is_empty());
        assert!(back.recovery_dtbo.is_empty());
        assert!(back.dtb.is_none());
    }

    #[test]
    fn the_table_that_rides_as_the_dtbo_keeps_the_place_it_rode_in() {
        let mut image = version1_image();
        image.ramdisk = vec![3; 8192]; // far smaller than the place below
        image.recovery_dtbo = vec![0xd7, 0xb7, 0xab, 0x1e, 5, 6, 7, 8];
        image.recovery_dtbo_offset = 32768;
        let table = image.recovery_dtbo.clone();
        let bytes = image.to_bytes().unwrap();
        assert_eq!(bytes.len(), 32768 + 8, "the image ends where the table ends");
        assert_eq!(&bytes[32768..], &table[..], "the table rides where it rode");
        assert!(bytes[20480..32768].iter().all(|b| *b == 0), "the room the table left is filled with zeroes");
    }

    #[test]
    fn a_changed_ramdisk_moves_the_digest_the_header_keeps() {
        let mut image = version1_image();
        image.ramdisk = vec![1; 40];
        let bytes = image.to_bytes().unwrap();
        let Header::V0(h) = BootImage::parse(&bytes).unwrap().header else { panic!("a version 1 image") };
        assert!(h.hash_digest.iter().any(|b| *b != 0), "the digest is made anew, not left empty");
        assert!(h.hash_digest[20..].iter().all(|b| *b == 0), "the digest follows the SHA-1 way: twenty bytes, twelve zeroes");
    }

    #[test]
    fn a_ramdisk_of_a_new_size_lands_on_the_positions_the_header_gives() {
        let mut image = version1_image();
        image.ramdisk = vec![3; 8192];
        let bytes = image.to_bytes().unwrap();
        let back = BootImage::parse(&bytes).unwrap();
        assert_eq!(back.ramdisk, vec![3; 8192]);
    }

    #[test]
    fn the_table_behind_the_parts_keeps_the_place_it_rode_in() {
        let mut image = version1_image();
        image.ramdisk = vec![3; 8192]; // far smaller than the place below
        image.trailing = vec![0xd7, 0xb7, 0xab, 0x1e, 5, 6, 7, 8];
        image.trailing_offset = 32768;
        let table = image.trailing.clone();
        let bytes = image.to_bytes().unwrap();
        assert_eq!(bytes.len(), 32768 + 8, "the image ends where the table ends");
        assert_eq!(&bytes[32768..], &table[..], "the table rides where it rode");
        assert!(bytes[20480..32768].iter().all(|b| *b == 0), "the room the table left is filled with zeroes");
        let back = BootImage::parse(&bytes).unwrap();
        // A re-parse cannot know the table's place — the header describes
        // only the parts — so the room before it rides along; what matters
        // is that the table is there, whole, at the end of the image.
        assert_eq!(&back.trailing[back.trailing.len() - 8..], &table[..], "the table is whole at the image's end");
        // Parts outgrowing the place push the table behind them.
        let mut grown = version1_image();
        grown.kernel = vec![1; 40000];
        grown.trailing = table.clone();
        grown.trailing_offset = 32768;
        let bytes = grown.to_bytes().unwrap();
        let back = BootImage::parse(&bytes).unwrap();
        assert_eq!(back.trailing, table, "the table rides behind the parts");
        assert!(back.trailing_offset >= 40000, "past the parts' end, page-aligned");
    }
}
