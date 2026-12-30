//! Codage et image d'UN état du candidat (spécification § 5.2, § 5.3 et § 5.7, avec les constantes du
//! § 16.6). Référence du format : géométrie et tampons sont refaits à chaque appel, sur le fil appelant.
//! Un émetteur demandera un rendu à tampons réutilisés (lot 3).

use super::geometry::UpGeometry;
use super::header::UpHeader;
use super::{codec_seed, pilot_levels_into, REVISION};
use crate::render::{paint_state, template, RenderError, StatePaint};

/// Bits des cellules de données de l'état (ordre ligne-major), pour les charges `payloads` (exactement
/// `B` charges de `8 + 256·m` octets, voir [`crate::packet`]).
pub fn state_cells(
    geo: &UpGeometry,
    tag: &[u8; 8],
    counter: u32,
    payloads: &[&[u8]],
) -> Result<Vec<u8>, RenderError> {
    let cap = geo.capacity();
    if payloads.len() != cap.blocks {
        return Err(RenderError::BlockCount {
            expected: cap.blocks,
            got: payloads.len(),
        });
    }
    let mut stream = vec![0u8; cap.blocks * cap.n];
    for (j, (p, out)) in payloads.iter().zip(stream.chunks_mut(cap.n)).enumerate() {
        geo.codec()
            .encode_into(p, codec_seed(tag, counter, j as u16), out)
            .map_err(|error| RenderError::Payload { block: j, error })?;
    }
    stream.extend(geo.padding_bits(tag, counter));
    let mut cells = vec![0u8; cap.data_cells];
    for (&c, bit) in geo.perm().iter().zip(stream) {
        cells[c as usize] = bit;
    }
    Ok(cells)
}

/// Image luma (`L × H` octets) de l'état décrit par `header`, portant `payloads`. Un en-tête reçu d'une
/// autre révision ou avec un drapeau ne se réémet pas (UP-2) : [`RenderError::Session`].
pub fn render_state(header: &UpHeader, payloads: &[&[u8]]) -> Result<Vec<u8>, RenderError> {
    if header.revision() != REVISION || header.flags() != 0 {
        return Err(RenderError::Session);
    }
    let f = header.format();
    let geo = UpGeometry::new((f.width, f.height, f.module), header.kind())
        .map_err(RenderError::Format)?;
    let (tag, counter) = (header.tag(), header.counter());
    let cells = state_cells(&geo, &tag, counter, payloads)?;
    let mut levels = vec![0u8; geo.capacity().pilots];
    pilot_levels_into(&tag, counter, &mut levels);
    let mut image = template(geo.layout());
    paint_state(
        &mut image,
        &StatePaint {
            geo: geo.common(),
            bits: &header.bits(),
            counter,
            levels: &levels,
            cells: &cells,
            parallel: false,
        },
    );
    Ok(image)
}
