//! Vue de l'ingestion du transport sur un état décodé (étape MIG-7b de
//! `docs/product/SDK_ARCHITECTURE.md` § 17) : [`StateDecoded`] implémente
//! [`vq_ff1::DecodedStateView`] en rendant ses propres champs, sans allocation ni copie. Le
//! décodeur n'est pas modifié ; `vq-rx` lit les états par ce trait et ne dépend plus de `vq-fast`.

use vq_ff1::DecodedStateView;

use super::banner::Ff1Header;
use super::decode::StateDecoded;

impl DecodedStateView for StateDecoded {
    #[inline]
    fn session(&self) -> &Ff1Header {
        &self.session
    }

    #[inline]
    fn counter(&self) -> u32 {
        self.report.counter
    }

    #[inline]
    fn block_count(&self) -> usize {
        self.report.blocks
    }

    #[inline]
    fn decoded_count(&self) -> usize {
        self.blocks.len()
    }

    #[inline]
    fn decoded_payload(&self, i: usize) -> &[u8] {
        &self.blocks[i].payload
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calib::pilots::PilotReport;
    use crate::ff1::decode::{DecodedBlock, StateReport};
    use crate::ff1::packet::{BlockHeader, BlockKind};
    use crate::ff1::Ff1Format;

    /// La vue rend les champs de l'état lui-même : session, compteur du COMPTE RENDU (distinct
    /// ici de celui du bandeau), blocs annoncés, blocs décodés et leurs charges, dans l'ordre et
    /// sans copie (mêmes adresses).
    #[test]
    fn view_returns_the_state_fields_without_copy() {
        let block = |index: usize, byte: u8| DecodedBlock {
            index,
            header: BlockHeader {
                kind: BlockKind::Padding,
                first_esi: 0,
                chunk: 0,
            },
            payload: vec![byte; 8 + 256],
            iterations: 1,
        };
        let st = StateDecoded {
            session: Ff1Header {
                format: Ff1Format {
                    width: 1280,
                    height: 800,
                    module: 8,
                    cell_px: 2,
                    code: 1,
                },
                flags: 0,
                counter: 41,
                tag: *b"VIEWTEST",
            },
            report: StateReport {
                counter: 42,
                blocks: 5,
                decoded: 2,
                ..StateReport::default()
            },
            calib: PilotReport::default(),
            blocks: vec![block(1, 0xA1), block(3, 0xB3)],
        };
        let v: &dyn DecodedStateView = &st;
        assert!(std::ptr::eq(v.session(), &st.session));
        assert_eq!(v.counter(), 42);
        assert_eq!(v.block_count(), 5);
        assert_eq!(v.decoded_count(), 2);
        for (i, b) in st.blocks.iter().enumerate() {
            assert!(std::ptr::eq(v.decoded_payload(i), b.payload.as_slice()));
        }
        assert_eq!(v.decoded_payload(1)[0], 0xB3);
    }
}
