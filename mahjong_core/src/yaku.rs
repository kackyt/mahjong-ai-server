//! 役の一覧と、役名・翻数の表。
//!
//! どの役が成立するかは [`crate::fast_agari`] だけが判定する。ここには表示と集計に
//! 必要なデータだけを置く。

/// 役。並び順は和了結果に表示する順。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Yaku {
    Riichi,
    Ippatsu,
    MenzenTsumo,
    Tanyao,
    Pinfu,
    Iipeikou,
    SanshokuDoujun,
    Ittsu,
    Chanta,
    Chiitoitsu,
    Toitoi,
    Sanankou,
    Sankantsu,
    SanshokuDoukou,
    Honroutou,
    Shousangen,
    Honitsu,
    Junchan,
    Ryanpeikou,
    Chinitsu,
    Kokushi13,
    Kokushi,
    SuuankouTanki,
    Suuankou,
    Daisangen,
    Daisuushii,
    Shousuushii,
    Tsuuiisou,
    Ryuuiisou,
    Chinroutou,
    Suukantsu,
    Chuuren,
    Bakaze,
    Jikaze,
    Haku,
    Hatsu,
    Chun,
}

impl Yaku {
    /// 表示順に並べたすべての役。添字は `as u8` の値と一致する。
    pub const ALL: [Self; 37] = [
        Self::Riichi,
        Self::Ippatsu,
        Self::MenzenTsumo,
        Self::Tanyao,
        Self::Pinfu,
        Self::Iipeikou,
        Self::SanshokuDoujun,
        Self::Ittsu,
        Self::Chanta,
        Self::Chiitoitsu,
        Self::Toitoi,
        Self::Sanankou,
        Self::Sankantsu,
        Self::SanshokuDoukou,
        Self::Honroutou,
        Self::Shousangen,
        Self::Honitsu,
        Self::Junchan,
        Self::Ryanpeikou,
        Self::Chinitsu,
        Self::Kokushi13,
        Self::Kokushi,
        Self::SuuankouTanki,
        Self::Suuankou,
        Self::Daisangen,
        Self::Daisuushii,
        Self::Shousuushii,
        Self::Tsuuiisou,
        Self::Ryuuiisou,
        Self::Chinroutou,
        Self::Suukantsu,
        Self::Chuuren,
        Self::Bakaze,
        Self::Jikaze,
        Self::Haku,
        Self::Hatsu,
        Self::Chun,
    ];

    /// `(役名, 門前の翻数, 副露時の翻数)`。役満は倍数を負で表す。
    const fn entry(self) -> (&'static str, i32, i32) {
        match self {
            Self::Riichi => ("立直", 1, 1),
            Self::Ippatsu => ("一発", 1, 1),
            Self::MenzenTsumo => ("門前清自摸和", 1, 1),
            Self::Tanyao => ("断么九", 1, 1),
            Self::Pinfu => ("平和", 1, 1),
            Self::Iipeikou => ("一盃口", 1, 1),
            Self::SanshokuDoujun => ("三色同順", 2, 1),
            Self::Ittsu => ("一気通貫", 2, 1),
            Self::Chanta => ("混全帯么九", 2, 1),
            Self::Chiitoitsu => ("七対子", 2, 2),
            Self::Toitoi => ("対々和", 2, 2),
            Self::Sanankou => ("三暗刻", 2, 2),
            Self::Sankantsu => ("三槓子", 2, 2),
            Self::SanshokuDoukou => ("三色同刻", 2, 2),
            Self::Honroutou => ("混老頭", 2, 2),
            Self::Shousangen => ("小三元", 2, 2),
            Self::Honitsu => ("混一色", 3, 2),
            Self::Junchan => ("純全帯么九", 3, 2),
            Self::Ryanpeikou => ("二盃口", 3, 3),
            Self::Chinitsu => ("清一色", 6, 5),
            Self::Kokushi13 => ("国士無双１３面", -2, -2),
            Self::Kokushi => ("国士無双", -1, -1),
            Self::SuuankouTanki => ("四暗刻単騎", -2, -2),
            Self::Suuankou => ("四暗刻", -1, -1),
            Self::Daisangen => ("大三元", -1, -1),
            Self::Daisuushii => ("大四喜", -2, -2),
            Self::Shousuushii => ("小四喜", -1, -1),
            Self::Tsuuiisou => ("字一色", -1, -1),
            Self::Ryuuiisou => ("緑一色", -1, -1),
            Self::Chinroutou => ("清老頭", -1, -1),
            Self::Suukantsu => ("四槓子", -1, -1),
            Self::Chuuren => ("九蓮宝燈", -1, -1),
            Self::Bakaze => ("場風", 1, 1),
            Self::Jikaze => ("自風", 1, 1),
            Self::Haku => ("役牌 白", 1, 1),
            Self::Hatsu => ("役牌 發", 1, 1),
            Self::Chun => ("役牌 中", 1, 1),
        }
    }

    /// 役名。風牌の役には、どの風かを含まない。
    pub const fn name(self) -> &'static str {
        self.entry().0
    }

    /// 翻数。役満は倍数を負で返す（ダブル役満なら `-2`）。
    #[inline]
    pub const fn han(self, menzen: bool) -> i32 {
        let (_, closed, open) = self.entry();
        if menzen {
            closed
        } else {
            open
        }
    }
}

/// 成立した役の集合。探索の内側で使うため、割り当てをしない。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct YakuSet(u64);

impl YakuSet {
    #[inline]
    pub fn insert(&mut self, yaku: Yaku) {
        self.0 |= 1 << yaku as u8;
    }

    #[inline]
    pub const fn contains(self, yaku: Yaku) -> bool {
        self.0 & (1 << yaku as u8) != 0
    }

    /// 成立した役を表示順に返す。
    pub fn iter(self) -> impl Iterator<Item = Yaku> {
        Yaku::ALL.into_iter().filter(move |&y| self.contains(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_indexed_by_discriminant() {
        for (i, yaku) in Yaku::ALL.into_iter().enumerate() {
            assert_eq!(i, yaku as usize, "{yaku:?}");
        }
    }

    #[test]
    fn set_iterates_in_display_order() {
        let mut set = YakuSet::default();
        set.insert(Yaku::Chun);
        set.insert(Yaku::Riichi);
        set.insert(Yaku::Honitsu);
        assert_eq!(
            set.iter().collect::<Vec<_>>(),
            [Yaku::Riichi, Yaku::Honitsu, Yaku::Chun]
        );
    }
}
