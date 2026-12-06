//! Statistiques de présentation DXGI de la chaîne d'échange (banc de mesure).
//!
//! wgpu ne publie pas les statistiques de présentation ; la chaîne d'échange DXGI est obtenue
//! par l'API « hal » de wgpu (`Surface::as_hal::<Dx12>()` → `IDXGISwapChain3`), puis
//! `IDXGISwapChain::GetFrameStatistics` donne, pour la dernière présentation arrivée à l'écran :
//! `PresentCount` (numéro de présentation), `PresentRefreshCount` (rafraîchissement où elle a
//! été affichée), `SyncRefreshCount` et `SyncQPCTime` (rafraîchissement et instant QPC du dernier
//! échantillonnage). Ces compteurs viennent du pilote et de DWM, pas de l'application : ils
//! permettent d'attribuer un rafraîchissement manqué sans se fier aux seuls intervalles mesurés.
//!
//! Limites : en mode composé (fenêtre, HDR actif), DXGI peut renvoyer
//! `DXGI_ERROR_FRAME_STATISTICS_DISJOINT` ou des compteurs de composition ; les erreurs sont
//! journalisées telles quelles (code HRESULT) et rien n'est supposé.
//!
//! Seul autre module `unsafe` du programme (avec `win32`) ; aucun pointeur n'en sort.
#![allow(unsafe_code)]

use serde::Serialize;

/// Statistiques de présentation (copie de `DXGI_FRAME_STATISTICS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FrameStats {
    pub present_count: u32,
    pub present_refresh_count: u32,
    pub sync_refresh_count: u32,
    pub sync_qpc: i64,
}

/// Accès en lecture seule aux statistiques de la chaîne d'échange (thread de rendu seulement).
pub struct SwapChainProbe {
    #[cfg(windows)]
    swap_chain: windows::Win32::Graphics::Dxgi::IDXGISwapChain3,
}

impl SwapChainProbe {
    /// Chaîne d'échange DX12 de `surface`, si la surface est configurée sur le backend DX12.
    pub fn from_surface(surface: &wgpu::Surface<'_>) -> Option<SwapChainProbe> {
        #[cfg(windows)]
        {
            // SAFETY : `as_hal` donne un accès en lecture à la surface hal pendant la durée de
            // vie de la garde ; on ne fait que cloner le pointeur COM de la chaîne d'échange
            // (AddRef), sans toucher à son état. La garde est relâchée à la fin du bloc.
            let hal = unsafe { surface.as_hal::<wgpu::hal::api::Dx12>() }?;
            let swap_chain = hal.swap_chain()?;
            Some(SwapChainProbe { swap_chain })
        }
        #[cfg(not(windows))]
        {
            let _ = surface;
            None
        }
    }

    /// `GetLastPresentCount` : numéro DXGI de la dernière présentation soumise ; l'erreur est le
    /// HRESULT.
    pub fn last_present_count(&self) -> Result<u32, u32> {
        #[cfg(windows)]
        {
            // SAFETY : appel en lecture seule sur une chaîne d'échange vivante (référence COM
            // détenue), sans pointeur fourni par l'appelant.
            unsafe { self.swap_chain.GetLastPresentCount() }.map_err(|e| e.code().0 as u32)
        }
        #[cfg(not(windows))]
        Err(0x8000_4001)
    }

    /// `GetFrameStatistics` ; l'erreur est le HRESULT (ex. `0x887A000B` = DISJOINT).
    pub fn frame_statistics(&self) -> Result<FrameStats, u32> {
        #[cfg(windows)]
        {
            use windows::Win32::Graphics::Dxgi::DXGI_FRAME_STATISTICS;
            let mut s = DXGI_FRAME_STATISTICS::default();
            // SAFETY : pointeur vers une structure locale de la bonne taille ; la chaîne
            // d'échange est vivante (référence COM détenue).
            match unsafe { self.swap_chain.GetFrameStatistics(&mut s) } {
                Ok(()) => Ok(FrameStats {
                    present_count: s.PresentCount,
                    present_refresh_count: s.PresentRefreshCount,
                    sync_refresh_count: s.SyncRefreshCount,
                    sync_qpc: s.SyncQPCTime,
                }),
                Err(e) => Err(e.code().0 as u32),
            }
        }
        #[cfg(not(windows))]
        Err(0x8000_4001)
    }
}
