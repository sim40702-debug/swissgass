//! File WAV a 16 bit, per ascoltare ciò che esce da [`crate::FuoriLinea`].

use std::io::{self, Write};
use std::path::Path;

/// Scrive un WAV stereo; `campioni` alterna sinistra e destra.
pub fn scrivi_wav(dove: &Path, campioni: &[f32], frequenza: u32) -> io::Result<()> {
    let byte = u32::try_from(campioni.len() * 2).map_err(io::Error::other)?;
    let mut f = io::BufWriter::new(std::fs::File::create(dove)?);
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + byte).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&frequenza.to_le_bytes())?;
    f.write_all(&(frequenza * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&byte.to_le_bytes())?;
    for x in campioni {
        let intero = (x.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        f.write_all(&intero.to_le_bytes())?;
    }
    f.flush()
}
