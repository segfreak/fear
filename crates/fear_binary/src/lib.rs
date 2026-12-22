use clap::ValueEnum;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

pub const MAGIC: &[u8; 4] = b"FEAR";
const FORMAT_VERSION: u16 = 3;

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

impl TryFrom<u8> for Compression {
    type Error = io::Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Zstd),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsupported compression algorithm: {value}"),
            )),
        }
    }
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
            let mut encoder = zstd::Encoder::new(writer, 19)?;
            bincode::serialize_into(&mut encoder, value).map_err(io::Error::other)?;
            let mut writer = encoder.finish()?;
            writer.flush()?;
        }
        Compression::None => {
            bincode::serialize_into(&mut writer, value).map_err(io::Error::other)?;
        }
    }

    Ok(())
}

pub fn read<T: serde::de::DeserializeOwned, R: Read>(reader: R) -> io::Result<T> {
    let mut reader = std::io::BufReader::new(reader);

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
        0 => bincode::deserialize_from(&mut reader).map_err(io::Error::other),
        1 => {
            let mut decoder = zstd::Decoder::with_buffer(reader)?;
            bincode::deserialize_from(&mut decoder).map_err(io::Error::other)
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
