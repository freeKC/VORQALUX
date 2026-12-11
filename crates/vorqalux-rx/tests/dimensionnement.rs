//! Constante de dimensionnement du récepteur FF1 de la façade (backlog IND-I1-29), TEST croisé :
//! `vorqalux_rx::ff1::MAX_RX_WINDOW` est égale à la fenêtre W maximale de l'émetteur
//! (`vq_sched::MAX_FAST_WINDOW`, dépendance de développement admise par la règle DEP-5 ; la
//! façade n'en a aucune dépendance normale, règle DEP-2), et c'est la valeur du runtime de
//! réception (une seule définition).

use vorqalux_rx::ff1::{ff1_limits, MAX_RX_WINDOW};

#[test]
fn receiver_window_matches_the_sender_maximum() {
    assert_eq!(MAX_RX_WINDOW, vq_sched::MAX_FAST_WINDOW);
    assert_eq!(
        MAX_RX_WINDOW,
        vorqalux_rx::runtime::fast::config::FAST_WINDOW
    );
    // Les limites qu'elle donne sont celles des récepteurs existants (`ff1_limits(128)`).
    assert_eq!(ff1_limits(MAX_RX_WINDOW), ff1_limits(128));
}
