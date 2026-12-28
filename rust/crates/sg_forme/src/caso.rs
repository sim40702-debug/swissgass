//! Numeri a caso ripetibili.

/// Generatore piccolo e veloce (xorshift*): lo stesso seme dà sempre la stessa casa, lo stesso albero.
#[derive(Clone, Debug)]
pub struct Caso(u64);

impl Caso {
    pub fn nuovo(seme: u64) -> Self {
        // si mescola bene anche un seme piccolo (0, 1, 2…)
        let mut z = seme.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Self((z ^ (z >> 31)) | 1)
    }
    /// Seme da due coordinate intere e un numero di serie.
    pub fn da_posto(x: i64, z: i64, serie: u64) -> Self {
        Self::nuovo(
            (x as u64)
                .wrapping_mul(0x9e37_79b1_85eb_ca87)
                .wrapping_add((z as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f))
                .wrapping_add(serie.wrapping_mul(0x1656_67b1_9e37_79f9)),
        )
    }
    pub fn u32(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }
    /// Tra 0 (compreso) e 1 (escluso).
    pub fn uno(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / 16_777_216.0
    }
    pub fn tra(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.uno()
    }
    pub fn capita(&mut self, probabilita: f32) -> bool {
        self.uno() < probabilita
    }
    /// Intero tra 0 e n-1.
    pub fn intero(&mut self, n: usize) -> usize {
        ((self.uno() * n as f32) as usize).min(n.saturating_sub(1))
    }
    /// Un elemento a caso (l'elenco non deve essere vuoto).
    pub fn scegli<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.intero(v.len())]
    }
    /// Indice scelto secondo i pesi.
    pub fn pesato(&mut self, pesi: &[f32]) -> usize {
        let mut t = self.uno() * pesi.iter().sum::<f32>();
        for (i, p) in pesi.iter().enumerate() {
            t -= p;
            if t < 0.0 {
                return i;
            }
        }
        pesi.len().saturating_sub(1)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ripetibile_e_ben_distribuito() {
        let (mut a, mut b) = (Caso::nuovo(7), Caso::nuovo(7));
        assert!((0..100).all(|_| a.u32() == b.u32()));
        let media = (0..10_000).map(|_| a.uno()).sum::<f32>() / 10_000.0;
        assert!((media - 0.5).abs() < 0.02);
        assert_ne!(Caso::da_posto(1, 2, 0).u32(), Caso::da_posto(2, 1, 0).u32());
    }
}
