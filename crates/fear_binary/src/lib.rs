use clap::ValueEnum;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

pub const MAGIC: &[u8; 4] = b"FEAR";
const FORMAT_VERSION: u16 = 2;

pub const fn format_version() -> u16 {
    FORMAT_VERSION
}

#[repr(u8)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
pub enum Compression {
    None = 0,
    #[default]
    Zstd = 1,
}

pub fn write<T: serde::Serialize, W: Write>(
    value: &T,
    writer: W,
    compression: Compression,
) -> io::Result<()> {
    let mut writer = writer;

    writer.write_all(MAGIC)?;
    writer.write_all(&FORMAT_VERSION.to_le_bytes())?;
    writer.write_all(&[compression as u8])?;

    match compression {
        Compression::Zstd => {
            let mut encoder = zstd::Encoder::new(writer, 6)?;
            bincode::serialize_into(&mut encoder, value).map_err(io::Error::other)?;
            encoder.finish()?;
        }
        Compression::None => {
            bincode::serialize_into(&mut writer, value).map_err(io::Error::other)?;
        }
    }

    Ok(())
}

pub fn read<T: serde::de::DeserializeOwned, R: Read>(mut reader: R) -> io::Result<T> {
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;

    if &magic != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid fear file signature",
        ));
    }

    let mut version = [0u8; 2];
    reader.read_exact(&mut version)?;

    let version = u16::from_le_bytes(version);

    if version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unsupported fear format version: {version}"),
        ));
    }

    let mut compression = [0u8; 1];
    reader.read_exact(&mut compression)?;

    match compression[0] {
        1 => {
            let decoder = zstd::Decoder::new(reader)?;

            bincode::deserialize_from(decoder).map_err(io::Error::other)
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsupported compression algorithm",
        )),
    }
}

pub fn write_to_file<T: serde::Serialize>(
    value: &T,
    path: &Path,
    compression: Compression,
) -> io::Result<()> {
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    write(value, writer, compression)
}

pub fn load_from_file<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<T> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    read(reader)
}
