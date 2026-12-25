//! Appels du système Linux (64 bits) : périphériques vidéo pour la capture V4L2 (module `v4l2`, qui
//! porte toute la logique), plus deux services : signaux d'arrêt et verrou de fichier du magasin.
//!
//! **Seul module du paquet où le code non sûr est admis sous Linux** (règle DEP-7 de
//! `docs/product/SDK_ARCHITECTURE.md` § 5, comme `mf` sous Windows). Chaque bloc porte sa
//! justification (« SÛRETÉ »). Aucun appel réseau.
//!
//! JAMAIS ESSAYÉ SUR UNE VRAIE WEBCAM (IND-I2-42).

#![allow(unsafe_code)]

use std::fs::File;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};

use crate::args::{CameraSel, CaptureRequest};
use crate::mode::NativeMode;
use crate::source::FrameSource;
use crate::v4l2::{self, Buffer, Buffers, Call, Errno, Node, Ready, System};

// Le codage des numéros d'appel et les tailles du module portable sont ceux de cette cible ; sinon la
// construction échoue ici.
const _: () = {
    const V: u32 = b'V' as u32;
    assert!(libc::_IOR::<v4l2::Capability>(V, 0) as u32 == v4l2::QUERYCAP);
    assert!(libc::_IOW::<libc::c_int>(V, 18) as u32 == v4l2::STREAMON);
    assert!(libc::_IOWR::<v4l2::Format>(V, 5) as u32 == v4l2::S_FMT);
    assert!(libc::_IOWR::<v4l2::Buffer>(V, 17) as u32 == v4l2::DQBUF);
    assert!(std::mem::size_of::<libc::timeval>() == 16);
    assert!(
        libc::EPERM == v4l2::EPERM
            && libc::ENOENT == v4l2::ENOENT
            && libc::EINTR == v4l2::EINTR
            && libc::EIO == v4l2::EIO
            && libc::ENXIO == v4l2::ENXIO
            && libc::EAGAIN == v4l2::EAGAIN
            && libc::EACCES == v4l2::EACCES
            && libc::EBUSY == v4l2::EBUSY
            && libc::ENODEV == v4l2::ENODEV
            && libc::EINVAL == v4l2::EINVAL
            && libc::ENOTTY == v4l2::ENOTTY
            && libc::ENOSPC == v4l2::ENOSPC
            && libc::ERANGE == v4l2::ERANGE
    );
};

fn errno(e: &std::io::Error) -> Errno {
    e.raw_os_error().unwrap_or(v4l2::EIO)
}

fn last_errno() -> Errno {
    errno(&std::io::Error::last_os_error())
}

// ---------------------------------------------------------------------------------------------
// Les cinq fonctions de la frontière (`crate::camera`)

pub fn camera_names() -> Result<Vec<String>, String> {
    v4l2::names(&Kernel)
}

pub fn camera_modes(sel: &CameraSel) -> Result<Vec<NativeMode>, String> {
    v4l2::modes(&Kernel, sel)
}

pub fn list(only: Option<&CameraSel>) -> Result<serde_json::Value, String> {
    v4l2::list(&Kernel, only)
}

pub fn open(req: &CaptureRequest) -> Result<Box<dyn FrameSource>, String> {
    Ok(Box::new(v4l2::open(&Kernel, req)?))
}

static STOP_FLAG: AtomicPtr<AtomicBool> = AtomicPtr::new(std::ptr::null_mut());
static INTERRUPTS: AtomicU32 = AtomicU32::new(0);

extern "C" fn on_signal(signal: libc::c_int) {
    // Second Ctrl+C : sortie immédiate, sans remise en état de la caméra. Une demande de fin ou la
    // fermeture du terminal n'est pas comptée : le système peut envoyer les deux de suite, et l'arrêt
    // propre doit aller à son terme.
    if signal == libc::SIGINT && INTERRUPTS.fetch_add(1, Ordering::AcqRel) >= 1 {
        // SÛRETÉ : `_exit` est admise dans un traitement de signal et ne revient pas.
        unsafe { libc::_exit(130) }
    }
    let flag = STOP_FLAG.load(Ordering::Acquire);
    // SÛRETÉ : nul ou venu d'une référence `'static` (`install_ctrl_c`) ; une écriture atomique est
    // admise dans un traitement de signal.
    if let Some(flag) = unsafe { flag.as_ref() } {
        flag.store(true, Ordering::Release);
    }
}

/// Branche sur `flag` Ctrl+C (`SIGINT`), la demande de fin (`SIGTERM`) et la fermeture du terminal
/// (`SIGHUP`). Un signal que le lanceur a demandé d'ignorer (`nohup`) le reste.
pub fn install_ctrl_c(flag: &'static AtomicBool) -> Result<(), String> {
    STOP_FLAG.store(std::ptr::from_ref(flag).cast_mut(), Ordering::Release);
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SÛRETÉ : structures locales mises à zéro (valeur admise : aucun drapeau, masque vide) puis
        // remplies ; `on_signal` a la signature attendue et ne fait que des opérations admises dans un
        // traitement de signal.
        let ok = unsafe {
            let mut old: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(signal, std::ptr::null(), &mut old) != 0 {
                false
            } else if old.sa_sigaction == libc::SIG_IGN {
                true
            } else {
                let mut new: libc::sigaction = std::mem::zeroed();
                new.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
                new.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut new.sa_mask);
                libc::sigaction(signal, &new, std::ptr::null_mut()) == 0
            }
        };
        if !ok {
            return Err(format!(
                "signal d'arrêt {signal} : {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Verrou de fichier

/// Fichier verrouillé, rendu à la destruction ; le système le rend aussi à la mort du processus.
#[derive(Debug)]
pub struct FileLock(File);

impl Drop for FileLock {
    fn drop(&mut self) {
        // Fermer ne suffit pas toujours : un programme lancé au même instant garde une copie du
        // descripteur jusqu'à son démarrage, et le verrou avec elle.
        // SÛRETÉ : appel sur un descripteur ouvert, sans pointeur.
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// Prend le verrou exclusif de `f` sans attendre ; `Ok(None)` : tenu ailleurs.
pub fn try_lock(f: File) -> std::io::Result<Option<FileLock>> {
    // SÛRETÉ : appel sur un descripteur ouvert, sans pointeur.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(Some(FileLock(f)));
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(None)
    } else {
        Err(e)
    }
}

// ---------------------------------------------------------------------------------------------
// Périphériques vidéo

/// Le noyau de ce poste.
pub(crate) struct Kernel;

/// Numéros des entrées `videoN` de `dir`.
fn video_numbers(dir: &Path) -> std::io::Result<Vec<u32>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let name = entry?.file_name();
        let digits = name.to_str().and_then(|n| n.strip_prefix("video"));
        if let Some(d) = digits.filter(|d| d.bytes().all(|b| b.is_ascii_digit())) {
            out.extend(d.parse::<u32>().ok());
        }
    }
    Ok(out)
}

impl System for Kernel {
    type Node = Device;

    fn numbers(&self) -> Result<Vec<u32>, Errno> {
        video_numbers(Path::new("/dev")).map_err(|e| errno(&e))
    }

    fn open(&self, number: u32) -> Result<Device, Errno> {
        // `O_CLOEXEC` est posé par la bibliothèque standard.
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(format!("/dev/video{number}"))
            .map(Device)
            .map_err(|e| errno(&e))
    }

    fn jpeg(&self) -> crate::mjpeg::ToLuma {
        crate::mjpeg_linux::decode
    }
}

/// Périphérique ouvert.
pub(crate) struct Device(File);

impl Device {
    fn fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }

    /// Appel de numéro `number`, refusé si `T` n'a pas la taille que ce numéro encode.
    fn ioctl<T>(&self, number: u32, arg: &mut T) -> Result<(), Errno> {
        if (number >> 16) & 0x3fff != std::mem::size_of::<T>() as u32 {
            return Err(v4l2::EINVAL);
        }
        loop {
            // SÛRETÉ : le descripteur est ouvert ; `arg` est une structure `repr(C)` valide et
            // exclusive, de la taille que le numéro encode : le noyau n'écrit pas au-delà.
            let r = unsafe {
                libc::ioctl(
                    self.fd(),
                    number as libc::Ioctl,
                    std::ptr::from_mut(arg).cast::<libc::c_void>(),
                )
            };
            if r >= 0 {
                return Ok(());
            }
            match last_errno() {
                v4l2::EINTR => {}
                e => return Err(e),
            }
        }
    }
}

impl Node for Device {
    type Buffers = Mapped;

    fn call(&self, call: Call<'_>) -> Result<(), Errno> {
        let mut kind = v4l2::VIDEO_CAPTURE as libc::c_int;
        let number = call.number();
        match call {
            Call::QueryCap(a) => self.ioctl(number, a),
            Call::EnumFormat(a) => self.ioctl(number, a),
            Call::GetFormat(a) => self.ioctl(number, a),
            Call::SetFormat(a) => self.ioctl(number, a),
            Call::EnumSizes(a) => self.ioctl(number, a),
            Call::EnumIntervals(a) => self.ioctl(number, a),
            Call::GetParm(a) => self.ioctl(number, a),
            Call::SetParm(a) => self.ioctl(number, a),
            Call::RequestBuffers(a) => self.ioctl(number, a),
            Call::QueryBuffer(a) => self.ioctl(number, a),
            Call::StreamOn => self.ioctl(number, &mut kind),
            Call::StreamOff => self.ioctl(number, &mut kind),
            Call::QueryCtrl(a) => self.ioctl(number, a),
            Call::QueryMenu(a) => self.ioctl(number, a),
            Call::GetCtrl(a) => self.ioctl(number, a),
            Call::SetCtrl(a) => self.ioctl(number, a),
        }
    }

    fn wait(&self, ms: i32) -> Result<Ready, Errno> {
        let mut p = libc::pollfd {
            fd: self.fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SÛRETÉ : une seule structure locale, comme annoncé.
        if unsafe { libc::poll(&mut p, 1, ms) } < 0 {
            return Err(last_errno());
        }
        let has = |bits: libc::c_short| p.revents & bits != 0;
        Ok(Ready {
            image: has(libc::POLLIN),
            error: has(libc::POLLERR),
            gone: has(libc::POLLHUP | libc::POLLNVAL),
        })
    }

    fn now_ns(&self) -> Option<i64> {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SÛRETÉ : écrit une structure locale.
        let r = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
        (r == 0).then(|| t.tv_sec * 1_000_000_000 + t.tv_nsec)
    }

    fn buffers(self: &Rc<Self>) -> Mapped {
        Mapped {
            device: self.clone(),
            maps: Vec::new(),
        }
    }
}

struct Mapping {
    start: NonNull<u8>,
    length: usize,
    /// Au pilote : contenu non lisible.
    queued: bool,
}

/// Tampons du pilote projetés en mémoire, rendus à la destruction. Une seule file par périphérique
/// ouvert (`v4l2::Stream`, seul appelant de [`Node::buffers`]) : une seconde ne saurait pas quels
/// tampons la première a remis au pilote. Le type reste donc privé au paquet.
pub(crate) struct Mapped {
    device: Rc<Device>,
    maps: Vec<Mapping>,
}

impl Buffers for Mapped {
    fn map(&mut self, length: u32, offset: u32) -> Result<(), Errno> {
        // SÛRETÉ : projection neuve à une adresse choisie par le système ; un échec est rendu, la
        // réussite est gardée avec sa longueur jusqu'à `munmap` (`Drop`).
        let p = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                length as usize,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                self.device.fd(),
                libc::off_t::from(offset),
            )
        };
        if p == libc::MAP_FAILED {
            return Err(last_errno());
        }
        let start = NonNull::new(p.cast::<u8>()).ok_or(v4l2::EINVAL)?;
        self.maps.push(Mapping {
            start,
            length: length as usize,
            queued: false,
        });
        Ok(())
    }

    fn queue(&mut self, b: &mut Buffer) -> Result<(), Errno> {
        // Toujours un tampon du pilote : jamais une adresse de ce processus.
        (b.kind, b.memory) = (v4l2::VIDEO_CAPTURE, v4l2::MEMORY_MMAP);
        let m = self.maps.get_mut(b.index as usize).ok_or(v4l2::EINVAL)?;
        let r = self.device.ioctl(v4l2::QBUF, b);
        // Un tampon refusé n'a pas changé de propriétaire.
        if r.is_ok() {
            m.queued = true;
        }
        r
    }

    fn dequeue(&mut self, b: &mut Buffer) -> Result<(), Errno> {
        (b.kind, b.memory) = (v4l2::VIDEO_CAPTURE, v4l2::MEMORY_MMAP);
        self.device.ioctl(v4l2::DQBUF, b)?;
        if let Some(m) = self.maps.get_mut(b.index as usize) {
            m.queued = false;
        }
        Ok(())
    }

    fn bytes(&self, index: u32) -> Option<&[u8]> {
        let m = self.maps.get(index as usize).filter(|m| !m.queued)?;
        // SÛRETÉ : projection de `length` octets, valide jusqu'à `Drop`. Le tampon n'est pas en file
        // (cette file est la seule du périphérique, voir [`Mapped`]) : le pilote n'y écrit pas, et
        // `queue` exige `&mut self`, donc aucune lecture en cours.
        Some(unsafe { std::slice::from_raw_parts(m.start.as_ptr(), m.length) })
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        for m in &self.maps {
            // SÛRETÉ : projection faite par `map`, rendue une seule fois ; plus aucune lecture en cours
            // (`&mut self`).
            unsafe { libc::munmap(m.start.as_ptr().cast(), m.length) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::tests::tmp;
    use std::io::Write;
    use std::os::fd::FromRawFd;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn only_numbered_video_entries_are_devices() {
        let d = tmp("dev");
        std::fs::create_dir_all(&d).unwrap();
        for n in ["video0", "video12", "video", "videos", "video1x", "vbi0"] {
            std::fs::write(d.join(n), "").unwrap();
        }
        let mut v = video_numbers(&d).unwrap();
        v.sort_unstable();
        assert_eq!(v, [0, 12]);
        std::fs::remove_dir_all(&d).unwrap();
        assert!(video_numbers(&d).is_err());
    }

    /// Vrais appels du noyau, sur ce qui n'est pas une caméra : les erreurs reviennent telles
    /// quelles, sans panique.
    #[test]
    fn the_kernel_refuses_what_is_not_a_camera() {
        let null = || {
            Device(
                File::options()
                    .read(true)
                    .write(true)
                    .open("/dev/null")
                    .unwrap(),
            )
        };
        let mut c = v4l2::Capability::default();
        assert_eq!(null().call(Call::QueryCap(&mut c)), Err(v4l2::ENOTTY));
        assert_eq!(null().call(Call::StreamOff), Err(v4l2::ENOTTY));
        assert!(Rc::new(null()).buffers().map(4096, 0).is_err());
        assert_eq!(Kernel.open(4_000_000).err(), Some(v4l2::ENOENT));
        assert!(null().now_ns().unwrap() > 0);
    }

    /// Projection en mémoire d'un vrai fichier : contenu relu, tampon inconnu refusé.
    #[test]
    fn a_mapping_is_read_back() {
        let d = tmp("projection");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("tampon");
        let want: Vec<u8> = (0..8192u32).map(|k| (k % 251) as u8).collect();
        std::fs::write(&p, &want).unwrap();
        let f = File::options().read(true).write(true).open(&p).unwrap();
        let mut b = Rc::new(Device(f)).buffers();
        b.map(8192, 0).unwrap();
        b.map(4096, 4096).unwrap();
        assert_eq!(b.bytes(0).unwrap(), want);
        assert_eq!(b.bytes(1).unwrap(), &want[4096..]);
        assert!(b.bytes(2).is_none());
        // Refusé par le noyau : le tampon reste lisible.
        let mut q = Buffer::default();
        assert_eq!(b.queue(&mut q), Err(v4l2::ENOTTY));
        assert_eq!(q.memory, v4l2::MEMORY_MMAP);
        assert!(b.bytes(0).is_some());
        q.index = 9;
        assert_eq!(b.queue(&mut q), Err(v4l2::EINVAL));
        drop(b);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Joue `body` dans un fil où le noyau répond lui-même, sans aucun pilote, aux appels de `answers`
    /// (numéro exact, erreur ; 0 : réussite), par un filtre seccomp limité à ce fil. Les numéros
    /// éprouvés sont donc ceux qui arrivent vraiment au noyau.
    fn with_answers(answers: &[(u32, Errno)], body: impl FnOnce() + Send) {
        let step = |code: u32, k: u32, jt: u8, jf: u8| libc::sock_filter {
            code: code as u16,
            jt,
            jf,
            k,
        };
        let load = libc::BPF_LD | libc::BPF_W | libc::BPF_ABS;
        let equal = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
        let ret = libc::BPF_RET | libc::BPF_K;
        // `struct seccomp_data` : numéro d'appel système à 0, second argument (32 bits bas) à 24.
        let mut filter = vec![
            step(load, 0, 0, 0),
            step(equal, libc::SYS_ioctl as u32, 1, 0),
            step(ret, libc::SECCOMP_RET_ALLOW, 0, 0),
            step(load, 24, 0, 0),
        ];
        for (number, errno) in answers {
            filter.push(step(equal, *number, 0, 1));
            filter.push(step(ret, libc::SECCOMP_RET_ERRNO | *errno as u32, 0, 0));
        }
        filter.push(step(ret, libc::SECCOMP_RET_ALLOW, 0, 0));
        std::thread::scope(|s| {
            s.spawn(|| {
                let program = libc::sock_fprog {
                    len: filter.len() as u16,
                    filter: filter.as_mut_ptr(),
                };
                // SÛRETÉ : programme et tableau locaux, vivants pendant l'appel ; le noyau les copie.
                // Sans l'option de synchronisation, seul ce fil est touché.
                unsafe {
                    assert_eq!(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0), 0);
                    let mode = libc::SECCOMP_MODE_FILTER;
                    assert_eq!(libc::prctl(libc::PR_SET_SECCOMP, mode, &program), 0);
                }
                body();
            });
        });
    }

    /// Chaque appel arrive au noyau sous son numéro exact : une inversion de deux lignes (lire et
    /// écrire une commande, démarrer et arrêter le flux) se verrait.
    #[test]
    fn every_call_reaches_the_kernel_under_its_own_number() {
        let mut answers = Vec::new();
        v4l2::tests::with_every_call(|_, number| {
            answers.push((number, 1000 + answers.len() as Errno));
        });
        assert_eq!(answers.len(), 16);
        with_answers(&answers, || {
            let null = Device(
                File::options()
                    .read(true)
                    .write(true)
                    .open("/dev/null")
                    .unwrap(),
            );
            let mut rank = 0;
            v4l2::tests::with_every_call(|call, _| {
                assert_eq!(null.call(call), Err(1000 + rank));
                rank += 1;
            });
            // Structure d'une autre taille que celle du numéro : jamais donnée au noyau.
            assert_eq!(null.ioctl(v4l2::G_CTRL, &mut 0u32), Err(v4l2::EINVAL));
        });
    }

    /// Tampon accepté par le noyau : illisible tant qu'il est au pilote, lisible une fois retiré.
    #[test]
    fn a_queued_buffer_cannot_be_read_until_the_kernel_gives_it_back() {
        let d = tmp("file-de-tampons");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("tampon");
        std::fs::write(&p, vec![7u8; 8192]).unwrap();
        with_answers(&[(v4l2::QBUF, 0), (v4l2::DQBUF, 0)], || {
            let f = File::options().read(true).write(true).open(&p).unwrap();
            let mut b = Rc::new(Device(f)).buffers();
            b.map(4096, 0).unwrap();
            b.map(4096, 4096).unwrap();
            let mut one = Buffer::default();
            one.index = 1;
            assert_eq!(b.queue(&mut one), Ok(()));
            assert!(b.bytes(1).is_none() && b.bytes(0).is_some());
            assert_eq!(b.dequeue(&mut one), Ok(()));
            assert_eq!(b.bytes(1).unwrap(), [7u8; 4096]);
            // Le noyau rendrait un tampon inconnu : aucun ne change d'état.
            one.index = 9;
            assert_eq!(b.dequeue(&mut one), Ok(()));
            assert!(b.bytes(9).is_none());
        });
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn waiting_is_bounded_and_sees_data_and_disconnection() {
        let mut ends = [0; 2];
        // SÛRETÉ : `pipe2` écrit deux descripteurs neufs dans un tableau local ; chacun va à un seul
        // fichier, qui le ferme.
        let (d, mut b) = unsafe {
            assert_eq!(libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC), 0);
            (
                Device(File::from_raw_fd(ends[0])),
                File::from_raw_fd(ends[1]),
            )
        };
        let t = std::time::Instant::now();
        assert_eq!(d.wait(30).unwrap(), Ready::default());
        assert!(t.elapsed().as_millis() >= 25);
        b.write_all(b"x").unwrap();
        assert!(d.wait(1000).unwrap().image);
        std::io::Read::read_exact(&mut &d.0, &mut [0u8]).unwrap();
        drop(b);
        assert!(d.wait(1000).unwrap().gone);
    }

    /// Le verrou est tenu entre deux ouvertures et rendu à la destruction, même si une copie du
    /// descripteur reste ouverte (celle d'un programme en train d'être lancé).
    #[test]
    fn a_file_lock_is_exclusive() {
        let d = tmp("flock");
        std::fs::create_dir_all(&d).unwrap();
        let open = || File::create(d.join("v")).unwrap();
        let f = open();
        let copy = f.try_clone().unwrap();
        let held = try_lock(f).unwrap();
        assert!(held.is_some());
        assert!(try_lock(open()).unwrap().is_none());
        drop(held);
        assert!(try_lock(open()).unwrap().is_some());
        drop(copy);
        std::fs::remove_dir_all(&d).unwrap();
    }

    const CHILD: &str = "VQ_ESSAI_SIGNAUX";
    const IGNORED: &str = "VQ_ESSAI_SIGNAUX_IGNORES";

    /// Traitement de départ des trois signaux, celui que le lanceur aurait donné. Un processus fils le
    /// fixe lui-même : une suite lancée en arrière-plan ignore Ctrl+C, et sous `nohup` la fermeture du
    /// terminal.
    fn start_with(handling: libc::sighandler_t) {
        for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            // SÛRETÉ : traitements prédéfinis du système.
            unsafe { libc::signal(s, handling) };
        }
    }

    /// Rôle du processus fils de l'essai suivant ; sans effet dans une suite ordinaire.
    #[test]
    fn signal_child() {
        static STOP: AtomicBool = AtomicBool::new(false);
        let Ok(signals) = std::env::var(CHILD) else {
            return;
        };
        let ignored = std::env::var_os(IGNORED).is_some();
        let start = if ignored {
            libc::SIG_IGN
        } else {
            libc::SIG_DFL
        };
        start_with(start);
        install_ctrl_c(&STOP).unwrap();
        for s in signals.split(',') {
            STOP.store(false, Ordering::Release);
            // SÛRETÉ : signal envoyé à ce fil, dont le traitement est installé ou ignoré.
            unsafe { libc::raise(s.parse().unwrap()) };
            assert_eq!(STOP.load(Ordering::Acquire), !ignored, "signal {s}");
        }
        std::process::exit(42);
    }

    /// Chaque signal demande l'arrêt propre ; seul un second Ctrl+C sort aussitôt. Un signal que le
    /// lanceur ignore le reste.
    #[test]
    fn stop_signals_ask_for_a_clean_stop() {
        let run = |signals: &[i32], ignored: bool| {
            let list: Vec<String> = signals.iter().map(i32::to_string).collect();
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            if ignored {
                child.env(IGNORED, "1");
            }
            let s = child
                .args(["--exact", "linux::tests::signal_child"])
                .env(CHILD, list.join(","))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .unwrap();
            assert_eq!(s.signal(), None, "tué par un signal");
            s.code().unwrap()
        };
        let (int, term, hup) = (libc::SIGINT, libc::SIGTERM, libc::SIGHUP);
        assert_eq!(run(&[int], false), 42);
        assert_eq!(run(&[hup, term, term, int], false), 42);
        assert_eq!(run(&[int, int], false), 130);
        assert_eq!(run(&[int, int, term, hup], true), 42);
    }

    const TERMINAL: &str = "VQ_ESSAI_TERMINAL";

    /// Rôle du processus fils de l'essai suivant : le programme lui-même (arrêt branché, rejeu lent,
    /// sortie sur la console) ; sans effet dans une suite ordinaire.
    #[test]
    fn terminal_child() {
        static STOP: AtomicBool = AtomicBool::new(false);
        let Some(d) = std::env::var_os(TERMINAL).map(std::path::PathBuf::from) else {
            return;
        };
        start_with(libc::SIG_DFL);
        install_ctrl_c(&STOP).unwrap();
        let args = crate::args::Args {
            sim: Some(d.join("jeu")),
            store: d.join("magasin"),
            out: d.join("recus"),
            ..crate::args::Args::default()
        };
        let mut src = crate::open_source(&args).unwrap();
        let code = crate::rx::run(&args, src.as_mut(), &STOP).unwrap();
        std::process::exit(i32::from(code));
    }

    /// Terminal fermé pendant une réception : `SIGHUP`, puis toute écriture refusée. L'arrêt est
    /// propre, la session finalisée et le bilan écrit.
    #[test]
    fn closing_the_terminal_still_finalizes_and_writes_the_report() {
        use std::io::Read;
        use std::os::unix::process::CommandExt;
        let d = tmp("terminal");
        // Vingt secondes de rejeu : la fin ne peut venir que du terminal.
        let ts: Vec<Option<i64>> = (0..600).map(|k| Some(1 + k * 33_333_333)).collect();
        crate::sim::tests::write_set(&d.join("jeu"), 64, 48, ts.len(), &ts);
        // SÛRETÉ : pseudo-terminal neuf ; le nom est écrit dans un tableau local, terminé par un zéro,
        // et le descripteur va à un seul fichier.
        let (mut screen, path) = unsafe {
            let fd = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC);
            assert!(fd >= 0);
            assert_eq!((libc::grantpt(fd), libc::unlockpt(fd)), (0, 0));
            let mut name = [0u8; 64];
            assert_eq!(libc::ptsname_r(fd, name.as_mut_ptr().cast(), name.len()), 0);
            (File::from_raw_fd(fd), text_path(&name))
        };
        let side = || {
            File::options()
                .read(true)
                .write(true)
                .custom_flags(libc::O_NOCTTY)
                .open(&path)
                .unwrap()
        };
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args(["--exact", "linux::tests::terminal_child", "--nocapture"])
            .env(TERMINAL, &d)
            .stdin(side())
            .stdout(side())
            .stderr(side());
        // SÛRETÉ : entre la séparation et le lancement, deux appels admis à cet endroit : session
        // neuve, dont ce terminal devient le terminal de contrôle.
        unsafe {
            child.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            })
        };
        let mut p = child.spawn().unwrap();
        // Ce processus rend ses copies du terminal : il ne reste que celles du fils.
        drop(child);
        let mut seen = Vec::new();
        let mut part = [0u8; 4096];
        while !String::from_utf8_lossy(&seen).contains("source : ") {
            let n = screen.read(&mut part).unwrap();
            seen.extend_from_slice(&part[..n]);
        }
        drop(screen);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let status = loop {
            if let Some(s) = p.try_wait().unwrap() {
                break s;
            }
            if std::time::Instant::now() > end {
                let _ = p.kill();
                panic!("la réception continue après la fermeture du terminal");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        assert_eq!(status.code(), Some(3), "{status}");
        let bilan = std::fs::read(d.join("recus/bilan-vq-webcam-rx.json")).unwrap();
        let j: serde_json::Value = serde_json::from_slice(&bilan).unwrap();
        assert_eq!(j["capture"]["arret"], "arrêt demandé (Ctrl+C)");
        assert!(j["session_finale"]["status"].is_string());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Chemin écrit par le système dans `raw`.
    fn text_path(raw: &[u8]) -> std::path::PathBuf {
        let end = raw.iter().position(|b| *b == 0).unwrap();
        std::str::from_utf8(&raw[..end]).unwrap().into()
    }
}
