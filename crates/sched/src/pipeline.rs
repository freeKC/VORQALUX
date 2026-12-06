//! Pré-calcul des présentations sur un thread de travail.
//!
//! Le changement de bloc coûte une relecture de 256 Kio, une revalidation Merkle et la
//! construction d'un encodeur RaptorQ : plusieurs millisecondes, ce qui peut dépasser le
//! budget d'une présentation (8,3 ms à 120 Hz). Le thread de travail fait avancer le
//! [`Broadcaster`] présentation logique par présentation logique et dépose chaque
//! [`TickFrame`] dans une file bornée ; le thread de rendu ne fait que des retraits non
//! bloquants. Si la file est vide, le rendu re-présente l'image précédente : l'état est
//! prolongé, aucun paquet n'est sauté puisque les présentations logiques sont consommées
//! dans l'ordre.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::broadcast::{Broadcaster, TickFrame};
use crate::error::TxError;

/// Résultat d'un retrait.
#[derive(Debug)]
pub enum PipelineEvent {
    /// Présentation logique suivante.
    Frame(Arc<TickFrame>),
    /// Rien de prêt : re-présenter l'image précédente.
    Pending,
    /// Le thread de travail s'est arrêté sur cette erreur (fichier modifié…). Délivrée une fois.
    Failed(TxError),
    /// Plus rien ne viendra (après `Failed` ou arrêt du thread).
    Closed,
}

type Item = Result<Arc<TickFrame>, TxError>;

/// File bornée de présentations préparées à l'avance.
pub struct FramePipeline {
    rx: Option<Receiver<Item>>,
    worker: Option<JoinHandle<Broadcaster>>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicUsize>,
    capacity: usize,
}

impl std::fmt::Debug for FramePipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FramePipeline")
            .field("capacity", &self.capacity)
            .field("ready", &self.ready())
            .finish_non_exhaustive()
    }
}

impl FramePipeline {
    /// Lance le thread de travail ; au plus `capacity` présentations d'avance (≥ 1).
    pub fn spawn(broadcaster: Broadcaster, capacity: usize) -> Result<FramePipeline, TxError> {
        if capacity == 0 {
            return Err(TxError::Config("file de pré-calcul de capacité nulle"));
        }
        let (tx, rx) = mpsc::sync_channel::<Item>(capacity);
        let stop = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicUsize::new(0));
        let worker = {
            let stop = Arc::clone(&stop);
            let ready = Arc::clone(&ready);
            std::thread::Builder::new()
                .name("vq-sched-precompute".into())
                .spawn(move || {
                    let mut b = broadcaster;
                    while !stop.load(Ordering::Relaxed) {
                        let item = b.step().map(Arc::new);
                        let failed = item.is_err();
                        // Compter avant l'envoi : le consommateur peut retirer l'élément aussitôt.
                        ready.fetch_add(1, Ordering::AcqRel);
                        if tx.send(item).is_err() {
                            ready.fetch_sub(1, Ordering::AcqRel);
                            break;
                        }
                        if failed {
                            break;
                        }
                    }
                    b
                })?
        };
        Ok(FramePipeline {
            rx: Some(rx),
            worker: Some(worker),
            stop,
            ready,
            capacity,
        })
    }

    /// Nombre de présentations prêtes dans la file.
    pub fn ready(&self) -> usize {
        self.ready.load(Ordering::Acquire)
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    fn map(&self, item: Item) -> PipelineEvent {
        self.ready.fetch_sub(1, Ordering::AcqRel);
        match item {
            Ok(f) => PipelineEvent::Frame(f),
            Err(e) => PipelineEvent::Failed(e),
        }
    }

    /// Retrait non bloquant : à appeler une fois par présentation réelle.
    pub fn try_next(&mut self) -> PipelineEvent {
        let Some(rx) = &self.rx else {
            return PipelineEvent::Closed;
        };
        match rx.try_recv() {
            Ok(item) => self.map(item),
            Err(TryRecvError::Empty) => PipelineEvent::Pending,
            Err(TryRecvError::Disconnected) => PipelineEvent::Closed,
        }
    }

    /// Retrait bloquant borné (amorçage avant le passage plein écran, tests).
    pub fn next_timeout(&mut self, timeout: Duration) -> PipelineEvent {
        let Some(rx) = &self.rx else {
            return PipelineEvent::Closed;
        };
        match rx.recv_timeout(timeout) {
            Ok(item) => self.map(item),
            Err(RecvTimeoutError::Timeout) => PipelineEvent::Pending,
            Err(RecvTimeoutError::Disconnected) => PipelineEvent::Closed,
        }
    }

    /// Arrête le thread et rend le diffuseur. Il a pu préparer des présentations jamais
    /// affichées : pour reprendre sans rien sauter, utiliser le `resume_state` de la dernière
    /// [`TickFrame`] effectivement présentée plutôt que l'état courant du diffuseur.
    pub fn stop(mut self) -> Result<Broadcaster, TxError> {
        self.shutdown().ok_or(TxError::WorkerGone)
    }

    fn shutdown(&mut self) -> Option<Broadcaster> {
        self.stop.store(true, Ordering::Relaxed);
        // Fermer la file débloque un thread en attente d'une place libre.
        self.rx = None;
        self.worker.take().and_then(|h| h.join().ok())
    }
}

impl Drop for FramePipeline {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}
