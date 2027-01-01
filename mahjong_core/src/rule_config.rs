use crate::mahjong_generated::open_mahjong::RuleT;

impl RuleT {
    /// 標準の半荘戦。FlatBuffers のゼロ初期化とは区別する。
    pub fn standard() -> Self {
        Self {
            enable_kuitan: true,
            enable_atozuke: true,
            initial_score: 25000,
            enable_tobi: true,
            nannyu_score: -1,
            enable_kuinaoshi: true,
            uradora_type: 2,
            enable_minus_riichi: true,
            enable_keiten: true,
            oyanagare_type: 0x0f,
            kan_in_riichi: 1,
            ..Default::default()
        }
    }

    pub fn update_to_default(&mut self) {
        *self = Self::standard();
    }
}
