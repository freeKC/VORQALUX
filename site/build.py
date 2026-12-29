#!/usr/bin/env python3
"""Construit le site statique de vorqalux.com dans site/dist/.

Bibliothèque standard de Python seulement (3.9 ou plus récent). Usage :

    python site/build.py                      construit site/dist/
    python site/build.py --demo CHEMIN        copie en plus le dossier de la démonstration
                                              (vorqalux-sender.js et son .wasm) vers dist/demo/
    python site/build.py --media DOSSIER      copie en plus les films (.mp4 de data/films.json,
                                              gardés hors dépôt) vers dist/media/ ; sans cette
                                              option, aucune section film n'est écrite
    python site/build.py --serve [--port N]   construit puis sert dist/ sur http://127.0.0.1:N/

Sources :
- site/data/site.json      réglages, pages, libellés communs ;
- site/data/targets.json   statut des cibles et des SDK (seul fichier à toucher à chaque release) ;
- site/data/media.json     captures et schémas dérivés (site/static/img/) employés par {{shot:…}} ;
- site/data/films.json     films employés par {{film:…}} (sous-titres dans site/static/film/ ; films et
                            affiches hors dépôt, dans le dossier --media) ;
- site/content/<langue>/<page>.html  corps des pages (en-tête « clé: valeur », puis « --- ») ;
- site/templates/          gabarit commun et dessins SVG en ligne ;
- site/static/             feuille de style, script, images dérivées ;
- assets/ du dépôt         identité graphique (logos, bannières, schémas, aperçus sociaux, icône,
                            palette), copiée telle quelle ;
- docs/PRIVACY.md et docs/PRIVACY.fr.md du dépôt : politique de confidentialité de l'application.

Les macros des pages s'écrivent {{nom}}, {{nom:argument}} ou {{nom:argument|texte}} ; voir
la fonction expand() et site/README.md.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import html
import http.server
import json
import re
import shutil
import subprocess
import struct
import sys
from pathlib import Path
from xml.sax.saxutils import escape as xml_escape

from art import dot_plot, head_art, highlight_rust, icon, vignette

SITE = Path(__file__).resolve().parent
REPO = SITE.parent
CONTENT = SITE / "content"
TEMPLATES = SITE / "templates"
STATIC = SITE / "static"
DATA = SITE / "data"

STATUSES = ("available", "beta", "experimental", "in_progress", "planned")

# Politique de sécurité du contenu, la même pour toutes les pages (démonstration comprise) : aucun
# script ni style en ligne, rien d'un autre hôte ; 'wasm-unsafe-eval' pour le composant WebAssembly.
CSP = ("default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; "
       "img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; worker-src 'self' blob:; "
       "media-src 'self' blob:; manifest-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'")
# frame-ancestors n'a d'effet qu'en en-tête HTTP (ignoré dans une balise meta).
CSP_HEADER = CSP + "; frame-ancestors 'none'"

# Motifs d'URL qui ne doivent jamais paraître sur le site (lien réservé aux testeurs de Play).
# (écrits en morceaux pour que check.py ne signale pas ce fichier lui-même)
FORBIDDEN_URL_PARTS = ("internal" + "test", "apps/" + "testing")

UI = {
    "en": {
        "store": "Store",
        "direct": "Outside the store",
        "install": "Installation",
        "source": "From the source code",
        "version": "Version",
        "requirements": "Requirements",
        "get": "Get it",
        "download": "Download",
        "sha256": "SHA-256",
        "status_of": "Status of",
        "details": "Details",
        "names": "Fixed names",
        "where": "In the repository",
        "guide": "Guide",
        "example_note": "Excerpt from {src}, shown as in the repository. The example is compiled and run by the tests of the repository.",
        "no_example": "No integration example yet: one will be shown here once it exists in the repository.",
        "demo_not_public": "Not publicly available yet: the Android app (version {v}) is in closed testing on Google Play. This page will link to it as soon as it is published.",
        "demo_get": "Get it from:",
        "published": "Published.",
        "demo_status": "Status of the applications",
        "screenshot": "Screenshot",
        "months": ["January", "February", "March", "April", "May", "June", "July", "August",
                   "September", "October", "November", "December"],
        "publisher": "Publisher",
        "host": "Hosting",
        "contact": "Contact",
        "brand_horizontal": "Horizontal logotype",
        "brand_stacked": "Stacked logotype",
        "brand_symbol": "Symbol",
        "brand_icon": "Application icon",
        "brand_banner": "Banner",
        "brand_social": "Social preview image",
        "theme_light": "light background",
        "theme_dark": "dark background",
        "publisher_note": "The code is published on GitHub",
        "website": "Website",
        "owner_fields": {"legal_form": "Legal form", "head_office": "Registered office",
                         "registration": "Registration", "publication_director": "Publication director"},
        "captions": "English",
        "video_title": "See a transfer",
        "video_warning": "The video shows a flickering screen. People with photosensitive epilepsy should not watch it.",
        "video_show": "Show the video",
    },
    "fr": {
        "store": "Boutique",
        "direct": "Hors boutique",
        "install": "Installation",
        "source": "Depuis le code source",
        "version": "Version",
        "requirements": "Prérequis",
        "get": "Obtenir",
        "download": "Télécharger",
        "sha256": "SHA-256",
        "status_of": "Statut de",
        "details": "Détails",
        "names": "Noms fixés",
        "where": "Dans le dépôt",
        "guide": "Guide",
        "example_note": "Extrait de {src}, tel qu'il figure dans le dépôt. L'exemple est compilé et exécuté par les tests du dépôt.",
        "no_example": "Pas encore d'exemple d'intégration : il paraîtra ici dès qu'il existera dans le dépôt.",
        "demo_not_public": "Pas encore disponible au public : l'application Android (version {v}) est en test fermé sur Google Play. Cette page y renverra dès sa publication.",
        "demo_get": "Où l'obtenir :",
        "published": "Publié.",
        "demo_status": "Statut des applications",
        "screenshot": "Capture d'écran",
        "months": ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août",
                   "septembre", "octobre", "novembre", "décembre"],
        "publisher": "Éditeur",
        "host": "Hébergement",
        "contact": "Contact",
        "brand_horizontal": "Logotype horizontal",
        "brand_stacked": "Logotype empilé",
        "brand_symbol": "Symbole",
        "brand_icon": "Icône d'application",
        "brand_banner": "Bannière",
        "brand_social": "Image de partage social",
        "theme_light": "fond clair",
        "theme_dark": "fond sombre",
        "publisher_note": "Le code est publié sur GitHub",
        "website": "Site",
        "owner_fields": {"legal_form": "Forme juridique", "head_office": "Siège",
                         "registration": "Immatriculation", "publication_director": "Directeur de la publication"},
        "captions": "Français",
        "video_title": "Voir un transfert",
        "video_warning": "La vidéo montre un écran qui scintille. Les personnes atteintes d'épilepsie photosensible ne doivent pas la regarder.",
        "video_show": "Afficher la vidéo",
    },
}

warnings: list[str] = []


def warn(msg: str) -> None:
    warnings.append(msg)
    print(f"ATTENTION : {msg}", file=sys.stderr)


def esc(text: str) -> str:
    return html.escape(text, quote=True)


def load_json(path: Path) -> dict:
    with path.open(encoding="utf-8") as f:
        return json.load(f)


def tr(value, lang: str) -> str:
    """Valeur traduite : chaîne commune ou dictionnaire {en, fr}."""
    if value is None:
        return ""
    if isinstance(value, dict):
        if lang not in value:
            raise SystemExit(f"traduction « {lang} » manquante : {value}")
        return value[lang]
    return str(value)


def format_date(iso: str, lang: str) -> str:
    y, m, d = (int(x) for x in iso.split("-"))
    month = UI[lang]["months"][m - 1]
    return f"{d} {month} {y}"


# --- Films (data/films.json) -------------------------------------------------------------------


def vtt_time(text: str) -> float:
    seconds = 0.0
    for part in text.split(":"):
        seconds = seconds * 60 + float(part)
    return seconds


def read_vtt(path: Path) -> list[tuple[float, float, str]]:
    """Répliques d'un fichier WebVTT : (début, fin, texte sans balises)."""
    text = path.read_text(encoding="utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")
    if not re.match(r"WEBVTT(?:[ \t]|$)", text.split("\n", 1)[0]):
        raise SystemExit(f"{path} : en-tête WEBVTT absent")
    cues = []
    # Une ligne vide, ou faite seulement d'espaces, sépare deux blocs (comme dans les navigateurs).
    for block in re.split(r"\n(?:[ \t]*\n)+", text.strip())[1:]:
        lines = block.split("\n")
        if lines[0].startswith(("NOTE", "STYLE", "REGION")):
            continue
        idx = next((i for i, line in enumerate(lines) if "-->" in line), None)
        if idx is None:
            continue
        m = re.match(r"\s*([\d:.]+)\s+-->\s+([\d:.]+)", lines[idx])
        if not m:
            raise SystemExit(f"{path} : horodatage illisible : {lines[idx]}")
        body = " ".join(strip_tags(line) for line in lines[idx + 1:] if line.strip())
        if body:
            cues.append((vtt_time(m.group(1)), vtt_time(m.group(2)), body))
    if not cues:
        raise SystemExit(f"{path} : aucune réplique")
    return cues


def transcript_paragraphs(cues: list[tuple[float, float, str]], gap: float = 0.5) -> list[str]:
    """Transcription sans horodatages : nouveau paragraphe après un silence d'au moins `gap` s."""
    paras: list[str] = []
    cur: list[str] = []
    last_end = 0.0
    for start, end, text in cues:
        if cur and start - last_end >= gap:
            paras.append(" ".join(cur))
            cur = []
        cur.append(text)
        last_end = end
    if cur:
        paras.append(" ".join(cur))
    return paras


def meta_text(text: str, lang: str) -> str:
    """Texte des métadonnées (JSON-LD, plan du site) avec l'apostrophe que la page affiche : la
    typographie française de la page la rend typographique, elle doit l'être ici aussi."""
    return re.sub(r"(?<=\w)'(?=\w)", "’", text) if lang == "fr" else text


def iso_duration(seconds: int) -> str:
    minutes, secs = divmod(int(seconds), 60)
    return "PT" + (f"{minutes}M" if minutes else "") + f"{secs}S"


def mp4_info(path: Path) -> dict:
    """Durée (s), largeur et hauteur de la piste vidéo, et place de l'index (boîte moov avant les
    données : lecture possible sans tout télécharger), lues dans les boîtes du fichier MP4."""
    total = path.stat().st_size
    moov = None
    moov_first = None
    with path.open("rb") as f:
        pos = 0
        while pos + 8 <= total:
            f.seek(pos)
            size, kind = struct.unpack(">I4s", f.read(8))
            head = 8
            if size == 1:
                size, head = struct.unpack(">Q", f.read(8))[0], 16
            elif size == 0:
                size = total - pos
            if size < head:
                break
            if kind == b"moov":
                moov = f.read(size - head)
                moov_first = True if moov_first is None else moov_first
            elif kind == b"mdat" and moov_first is None:
                moov_first = False
            pos += size
    if moov is None:
        raise SystemExit(f"{path} : boîte moov absente, fichier MP4 illisible")

    def boxes(buf: bytes):
        i = 0
        while i + 8 <= len(buf):
            size, kind = struct.unpack(">I4s", buf[i:i + 8])
            if size < 8:
                break
            yield kind, buf[i + 8:i + size]
            i += size

    info = {"duration": None, "width": None, "height": None, "faststart": bool(moov_first)}
    for kind, body in boxes(moov):
        if kind == b"mvhd":
            timescale, dur = struct.unpack(">IQ", body[20:32]) if body[0] == 1 else struct.unpack(">II", body[12:20])
            info["duration"] = dur / timescale
        elif kind == b"trak":
            for sub, b2 in boxes(body):
                if sub == b"tkhd":
                    off = 4 + (32 if b2[0] == 1 else 20) + 16 + 36
                    w, h = struct.unpack(">II", b2[off:off + 8])
                    if w and info["width"] is None:
                        info["width"], info["height"] = w >> 16, h >> 16
    return info


# --- Validation des données --------------------------------------------------------------------


REPO_PATHS: dict[str, str] = {}


def repo_path(path: str) -> str:
    """Chemin réel dans le dépôt : « @clé » ou « @clé/suite » passe par la table repo_paths de
    site.json, seul endroit à changer si le dépôt est rangé autrement."""
    path = path.strip("/")
    if path.startswith("@"):
        key, _, rest = path[1:].partition("/")
        if key not in REPO_PATHS:
            raise SystemExit(f"chemin du dépôt inconnu : @{key} (table repo_paths de site.json)")
        path = REPO_PATHS[key] + ("/" + rest if rest else "")
    return path


def validate(site: dict, targets: dict) -> None:
    REPO_PATHS.update(site.get("repo_paths") or {})
    errors = []
    langs = site["languages"]
    for key in STATUSES:
        if key not in targets["status_labels"]:
            errors.append(f"libellé de statut manquant : {key}")

    def check_url(url, where):
        if url is None:
            return
        if not isinstance(url, str) or not url.startswith("https://"):
            errors.append(f"{where} : l'URL doit commencer par https:// ({url!r})")
        elif any(part in url for part in FORBIDDEN_URL_PARTS):
            errors.append(f"{where} : lien réservé aux testeurs interdit sur le site ({url})")

    check_url(site.get("youtube"), "site.json, chaîne YouTube")
    for t in targets["targets"]:
        where = f"cible {t['id']}"
        if t["status"] not in STATUSES:
            errors.append(f"{where} : statut inconnu {t['status']!r}")
        for lang in langs:
            if isinstance(t.get("summary"), dict) and lang not in t["summary"]:
                errors.append(f"{where} : résumé {lang} manquant")
            if isinstance(t.get("summary_published"), dict) and lang not in t["summary_published"]:
                errors.append(f"{where} : résumé publié {lang} manquant")
        public = False
        for ch in t.get("channels", []):
            check_url(ch.get("url"), f"{where}, canal {tr(ch['name'], 'en')}")
            if ch.get("url"):
                public = True
                if not ch.get("install"):
                    errors.append(f"{where} : un canal public doit avoir ses instructions (install)")
                sha = ch.get("sha256")
                if ch["kind"] == "direct" and not (isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{64}", sha)):
                    errors.append(f"{where} : un fichier hors boutique publié exige son SHA-256 (64 chiffres hexadécimaux)")
        if t["status"] == "available" and not public:
            errors.append(f"{where} : « available » exige au moins un canal avec une URL publique")
    for s in targets["sdk"]:
        if s["status"] not in STATUSES:
            errors.append(f"SDK {s['id']} : statut inconnu {s['status']!r}")
        if s.get("release"):
            check_url(s["release"].get("url"), f"SDK {s['id']}, release")
        for ex in s.get("examples", []):
            src = REPO / repo_path(ex["source"])
            text = src.read_text(encoding="utf-8") if src.exists() else None
            if text is None and ex.get("pending_ref"):
                # Exemple d'une branche pas encore fusionnée : lu dans git, en avertissement.
                got = subprocess.run(["git", "-C", str(REPO), "show", f"{ex['pending_ref']}:{repo_path(ex['source'])}"],
                                     capture_output=True, text=True, encoding="utf-8")
                if got.returncode == 0:
                    text = got.stdout
                    warn(f"SDK {s['id']} : exemple lu sur {ex['pending_ref']} ({ex['source']}), en attente de fusion")
            if text is None:
                errors.append(f"SDK {s['id']} : la source de l'exemple n'existe pas ({ex['source']})")
            else:
                # Chaque ligne de code montrée doit figurer telle quelle dans la source.
                for line in ex["code"].splitlines():
                    if line.strip() and line.strip() not in text:
                        errors.append(f"SDK {s['id']} : ligne absente de {ex['source']} : {line.strip()}")
    if errors:
        raise SystemExit("Données invalides :\n- " + "\n- ".join(errors))


# --- Fragments engendrés depuis les données ---------------------------------------------------


class Builder:
    def __init__(self, site: dict, targets: dict, dist: Path):
        self.site = site
        self.targets = targets
        self.dist = dist
        self.repo = site["repo"].rstrip("/")
        self.branch = site.get("repo_branch", "main")
        self.domain = site["domain"].rstrip("/")
        self.used_assets: set[tuple[Path, str]] = set()
        self.receiver = False
        self.sender = False
        self.missing_repo_paths: set[str] = set()
        self.media = load_json(DATA / "media.json")
        self.assets = {"css": "/assets/css/site.css", "theme": "/assets/js/theme.js",
                       "site": "/assets/js/site.js", "hero": "/assets/js/hero.js"}
        self.hero_art = (TEMPLATES / "hero-art.svg").read_text(encoding="utf-8").strip()
        self.base = (TEMPLATES / "base.html").read_text(encoding="utf-8")
        self.page_id = ""
        self.faq_items: list[tuple[str, str]] = []
        # Films : déclarés (films.json), installés (--media), et placés page par page (macro {{film:…}}),
        # ce qui donne leurs données structurées, leurs balises Open Graph et le plan du site.
        self.film_specs: dict[str, dict] = {}
        self.films: dict[str, dict] = {}
        self.film_labels: dict = {}
        self.film_cues: dict[tuple[str, str], list[tuple[float, float, str]]] = {}
        self.films_on_page: dict[tuple[str, str], list[dict]] = {}

    # URL

    def url(self, page: str, lang: str) -> str:
        try:
            return self.site["pages"][page][lang]
        except KeyError:
            raise SystemExit(f"page inconnue : {page}") from None

    def repo_url(self, path: str | None) -> str:
        if not path:
            return self.repo
        path = repo_path(path)
        if path in ("issues", "releases", "security") or path.startswith(("issues/", "releases/")):
            return f"{self.repo}/{path}"
        local = REPO / path
        exported = {"LICENSE", "NOTICE", "README.md", "README.fr.md", "SECURITY.md"}  # écrits par l'export public
        if local.is_dir():
            kind = "tree"
        elif local.is_file() or path in exported:
            kind = "blob"
        else:
            kind = "blob" if "." in path.rsplit("/", 1)[-1] else "tree"
            if path not in self.missing_repo_paths:
                self.missing_repo_paths.add(path)
                warn(f"lien vers le dépôt : {path} absent de cette copie (à vérifier avant publication)")
        return f"{self.repo}/{kind}/{self.branch}/{path}"

    def report_url(self, name: str) -> str:
        if not (REPO / repo_path(f"@reports/{name}.md")).exists():
            raise SystemExit(f"rapport inconnu : {name}")
        return self.repo_url(f"@reports/{name}.md")

    # Images

    def themed(self, light: str, dark: str, alt: str, width: int, height: int, cls: str = "",
               lazy: bool = False) -> str:
        """Image du kit en variante sombre ou claire selon le thème du site (data-theme).

        Les deux variantes sont écrites ; la feuille de style masque celle qui ne sert pas. Une
        image masquée et différée (loading=lazy) n'est pas téléchargée."""
        extra = ' loading="lazy" decoding="async"' if lazy else ""
        klass = f" {cls}" if cls else ""
        return (f'<span class="themed{klass}">'
                f'<img class="on-dark" src="{dark}" alt="{esc(alt)}" width="{width}" height="{height}"{extra}>'
                f'<img class="on-light" src="{light}" alt="{esc(alt)}" width="{width}" height="{height}"'
                f' loading="lazy" decoding="async"></span>')

    def diagram(self, ident: str, alt: str, lang: str) -> str:
        light = REPO / "assets" / "diagrams" / f"{ident}-{lang}-light.svg"
        dark = REPO / "assets" / "diagrams" / f"{ident}-{lang}-dark.svg"
        for f in (light, dark):
            if not f.exists():
                raise SystemExit(f"schéma introuvable : {f}")
            self.used_assets.add((f, f"assets/diagrams/{f.name}"))
        head = light.read_text(encoding="utf-8")[:400]
        w = int(re.search(r'width="(\d+)"', head).group(1))
        h = int(re.search(r'height="(\d+)"', head).group(1))
        return self.themed(f"/assets/diagrams/{light.name}", f"/assets/diagrams/{dark.name}", alt, w, h,
                           "diagram-img", lazy=True)

    def shot(self, ident: str, caption: str, lang: str) -> str:
        m = self.media.get(ident)
        if m is None:
            raise SystemExit(f"image inconnue dans media.json : {ident}")
        name = m["file"].replace("{lang}", lang)
        for ext in ("webp", "png"):
            if not (STATIC / "img" / f"{name}.{ext}").exists():
                raise SystemExit(f"image dérivée absente : static/img/{name}.{ext} (lancer tools/derive_images.py)")
        frame = m.get("frame", "none")
        picture = (f'<picture><source type="image/webp" srcset="/assets/img/{name}.webp">'
                   f'<img src="/assets/img/{name}.png" alt="{esc(tr(m["alt"], lang))}" width="{m["width"]}" '
                   f'height="{m["height"]}" loading="lazy" decoding="async"></picture>')
        if frame != "none":
            picture = f'<div class="device device-{frame}"><span class="glare" aria-hidden="true"></span>{picture}</div>'
        cap = f"<figcaption>{caption}</figcaption>" if caption else ""
        return f'<figure class="shot shot-{frame}">{picture}{cap}</figure>'

    def banner(self, lang: str) -> str:
        alt = {"en": "VORQALUX: Data travels as light. Open optical file transfer. Look. Capture. Receive.",
               "fr": "VORQALUX : les données voyagent par la lumière. Transfert optique ouvert de fichiers. Look. Capture. Receive."}[lang]
        return self.themed(f"/assets/brand/banner-{lang}-light.svg", f"/assets/brand/banner-{lang}-dark.svg",
                           alt, 1280, 380, "banner")

    # Fragments engendrés depuis les données

    def badge(self, status: str, lang: str) -> str:
        label = tr(self.targets["status_labels"][status], lang)
        return f'<span class="status status-{status}"><span class="dot" aria-hidden="true"></span>{esc(label)}</span>'

    def public_channels(self, target: dict) -> list[dict]:
        return [c for c in target.get("channels", []) if c.get("url")]

    def summary_of(self, target: dict) -> dict:
        """Résumé d'une cible : summary_published dès qu'un canal est publié, summary sinon."""
        if self.public_channels(target) and target.get("summary_published"):
            return target["summary_published"]
        return target["summary"]

    def status_grid(self, lang: str) -> str:
        items = []
        for t in self.targets["targets"]:
            href = f"{self.url('download', lang)}#{t['id']}"
            items.append(
                f'<li class="reveal"><a class="status-tile status-tile-{t["status"]}" href="{href}">'
                f'{icon(t.get("icon", "desktop"))}'
                f'<span class="tile-name">{esc(t["name"])}</span>'
                f'<span class="tile-role">{esc(tr(t.get("role"), lang))}</span>'
                f"{self.badge(t['status'], lang)}</a></li>"
            )
        return '<ul class="status-grid">' + "".join(items) + "</ul>"

    def marquee(self, lang: str) -> str:
        """Bandeau défilant : décoratif (aria-hidden), l'information accessible est dans la grille des
        statuts et la page Télécharger. Les cibles visées sont intercalées entre les autres et des
        faits mesurés, pour ne jamais en aligner plusieurs d'affilée."""
        facts = [
            {"en": "30 MiB filmed with no network", "fr": "30 Mio filmés sans réseau"},
            {"en": "SHA-256 checked on every file", "fr": "SHA-256 vérifié pour chaque fichier"},
            {"en": "No internet permission on Android", "fr": "Aucune autorisation internet sur Android"},
        ]
        ready = [t for t in self.targets["targets"] if t["status"] != "planned"]
        planned = [t for t in self.targets["targets"] if t["status"] == "planned"]
        seq: list = []
        while ready or planned or facts:
            for pool in (ready, planned, facts):
                if pool:
                    seq.append(pool.pop(0))

        def item(x) -> str:
            if "status" in x:
                return (f'<li><span class="m-name">{esc(x["name"])}</span>'
                        f'<span class="m-status status-{x["status"]}"><span class="dot"></span>'
                        f'{esc(tr(self.targets["status_labels"][x["status"]], lang))}</span></li>')
            return f'<li><span class="m-fact">{esc(tr(x, lang))}</span></li>'
        items = "".join(item(x) for x in seq)
        return (f'<div class="marquee" aria-hidden="true"><div class="marquee-track">'
                f'<ul>{items}</ul><ul>{items}</ul></div></div>')

    def targets_block(self, lang: str) -> str:
        ui = UI[lang]
        out = ['<div class="targets">']
        for t in self.targets["targets"]:
            tid = t["id"]
            parts = [f'<article class="target target-{t["status"]} reveal" id="{tid}" aria-labelledby="t-{tid}">']
            parts.append('<header class="target-head">')
            parts.append(f'<span class="target-icon">{icon(t.get("icon", "desktop"))}</span>')
            parts.append(f'<div class="target-title"><h3 id="t-{tid}">{esc(t["name"])}</h3>')
            if t.get("role"):
                parts.append(f'<p class="target-role">{esc(tr(t["role"], lang))}</p>')
            parts.append("</div>")
            parts.append(f'<div class="target-meta">{self.badge(t["status"], lang)}')
            if t.get("version"):
                parts.append(f'<span class="version">{ui["version"]} {esc(t["version"])}</span>')
            parts.append("</div></header>")
            if t.get("shot"):
                parts.append(f'<div class="target-shot">{self.shot(t["shot"], tr(t.get("shot_caption"), lang), lang)}</div>')
            elif t.get("scene"):
                parts.append(f'<div class="target-scene">{self.scene(t["scene"], lang, small=True)}</div>')
            # Dès qu'un canal est publié (url renseignée), summary_published remplace le résumé
            # d'avant publication (qui dit souvent « rien n'est encore publié »).
            parts.append(f'<p class="target-summary">{esc(tr(self.summary_of(t), lang))}</p>')
            if t.get("requirements"):
                parts.append(f'<p class="target-req"><span class="k">{ui["requirements"]}</span> '
                             f'{esc(tr(t["requirements"], lang))}</p>')
            parts.append('<dl class="channels">')
            for ch in t.get("channels", []):
                kind = ui["store"] if ch["kind"] == "store" else ui["direct"]
                name = tr(ch["name"], lang)
                # Canal publié : l'état « visé » saisi avant publication ne s'affiche plus ; un texte
                # propre à la publication peut être donné par state_published.
                state = (tr(ch.get("state_published"), lang) if ch.get("state_published") else ui["published"]) \
                    if ch.get("url") else tr(ch.get("state"), lang)
                dd = [f'<span class="ch-state">{esc(state)}</span>']
                if ch.get("url"):
                    label = ui["get"] if ch["kind"] == "store" else ui["download"]
                    dd.append(f' <a class="button small primary" href="{esc(ch["url"])}" rel="noopener">{label}</a>')
                    if ch.get("sha256"):
                        dd.append(f'<br><span class="k">{ui["sha256"]}</span> <code class="hash">{esc(ch["sha256"])}</code>')
                live = " is-live" if ch.get("url") else ""
                parts.append(f'<div class="channel channel-{ch["kind"]}{live}"><dt><span class="k">{kind}</span> '
                             f'{esc(name)}</dt><dd>{"".join(dd)}</dd></div>')
            parts.append("</dl>")
            for ch in self.public_channels(t):
                steps = tr(ch.get("install"), lang) if isinstance(ch.get("install"), dict) else []
                if steps:
                    parts.append(f'<div class="install"><h4>{ui["install"]} · {esc(tr(ch["name"], lang))}</h4><ol>'
                                 + "".join(f"<li>{esc(s)}</li>" for s in steps) + "</ol></div>")
            if t.get("source"):
                link = self.repo_url(t.get("source_path")) if t.get("source_path") else self.repo
                parts.append(f'<p class="target-source"><span class="k">{ui["source"]}</span> '
                             f'{esc(tr(t["source"], lang))} <a href="{esc(link)}" rel="noopener">'
                             f'<code>{esc(repo_path(t["source_path"]) if t.get("source_path") else "GitHub")}</code></a>.</p>')
            parts.append("</article>")
            out.append("".join(parts))
        out.append("</div>")
        return "\n".join(out)

    def sdk_guides(self) -> dict[str, str]:
        """Page du guide de chaque entrée sdk, lue dans docs/sdk/status.json (champ doc de la pile
        dont site_sdk_id est l'identifiant de l'entrée) : une seule source pour les deux tables."""
        if not hasattr(self, "_sdk_guides"):
            status = load_json(REPO / repo_path("@sdk-docs/status.json"))
            self._sdk_guides = {st["site_sdk_id"]: st["doc"] for st in status.get("stacks", [])
                                if st.get("site_sdk_id") and st.get("doc")}
        return self._sdk_guides

    def sdk_block(self, lang: str) -> str:
        ui = UI[lang]
        out = ['<div class="sdk-list">']
        for s in self.targets["sdk"]:
            sid = s["id"]
            parts = [f'<article class="sdk sdk-{s["status"]} reveal" id="sdk-{sid}" aria-labelledby="s-{sid}">']
            parts.append('<header class="sdk-head">')
            parts.append(f'<p class="sdk-kind">{esc(tr(s["kind"], lang))}</p>')
            parts.append(f'<h3 id="s-{sid}"><code>{esc(s["name"])}</code></h3>')
            parts.append(f'<div class="target-meta">{self.badge(s["status"], lang)}')
            if s.get("version"):
                parts.append(f'<span class="version">{ui["version"]} {esc(s["version"])}</span>')
            parts.append("</div></header>")
            parts.append(f'<p class="target-summary">{esc(tr(s["summary"], lang))}</p>')
            if s.get("requirements"):
                parts.append(f'<p class="target-req"><span class="k">{ui["requirements"]}</span> '
                             f'{esc(tr(s["requirements"], lang))}</p>')
            if s.get("release"):
                # Bibliothèques publiées seules : lien vers la release GitHub, qui porte les empreintes.
                rel = s["release"]
                parts.append(f'<p class="target-source"><a class="button small primary" href="{esc(rel["url"])}" '
                             f'rel="noopener">{ui["download"]}</a> {esc(tr(rel["label"], lang))}</p>')
            if s.get("paths"):
                links = " · ".join(f'<a href="{esc(self.repo_url(p))}" rel="noopener"><code>{esc(repo_path(p))}</code></a>'
                                   for p in s["paths"])
                parts.append(f'<p class="target-source"><span class="k">{ui["where"]}</span> {links}</p>')
            for proto in s.get("prototypes", []):
                # Prototype : dit comme tel, jamais comme un composant disponible.
                links = " · ".join(f'<a href="{esc(self.repo_url(p))}" rel="noopener"><code>{esc(repo_path(p))}</code></a>'
                                   for p in proto["paths"])
                parts.append(f'<p class="target-source"><span class="k">{esc(tr(proto["label"], lang))}</span> {links}</p>')
            guide = self.sdk_guides().get(sid)
            if guide:
                path = f"@sdk-docs/{lang}/{guide}"
                parts.append(f'<p class="target-source"><span class="k">{ui["guide"]}</span> '
                             f'<a href="{esc(self.repo_url(path))}" rel="noopener"><code>{esc(repo_path(path))}</code></a></p>')
            if s.get("names"):
                names = " ".join(f'<code class="chip-code">{esc(n)}</code>' for n in s["names"])
                parts.append(f'<p class="target-source"><span class="k">{ui["names"]}</span> {names}</p>')
            examples = s.get("examples", [])
            for ex in examples:
                src_link = (f'<a href="{esc(self.repo_url(ex["source"]))}" rel="noopener">'
                            f'<code>{esc(repo_path(ex["source"]))}</code></a>')
                code = highlight_rust(ex["code"]) if ex.get("lang") == "rust" else esc(ex["code"])
                parts.append(
                    '<figure class="code">'
                    f'<div class="code-bar" aria-hidden="true"><span></span><span></span><span></span>'
                    f'<em>{esc(repo_path(ex["source"]).rsplit("/", 1)[-1])}</em></div>'
                    f'<pre tabindex="0"><code class="language-{esc(ex.get("lang", "text"))}">{code}</code></pre>'
                    f'<figcaption><strong>{esc(tr(ex["title"], lang))}</strong>'
                    f'<span>{ui["example_note"].format(src=src_link)}</span></figcaption>'
                    "</figure>")
            if not examples:
                note = esc(tr(s["example_note"], lang)) if s.get("example_note") else ui["no_example"]
                parts.append(f'<p class="no-example">{note}</p>')
            parts.append("</article>")
            out.append("".join(parts))
        out.append("</div>")
        return "\n".join(out)

    def demo_install(self, lang: str) -> str:
        ui = UI[lang]
        android = next(t for t in self.targets["targets"] if t["id"] == "android")
        # Les deux applications de téléphone reçoivent : Android d'abord, puis l'iPhone.
        public = self.public_channels(android) + [
            c for t in self.targets["targets"] if t["id"] == "ios" for c in self.public_channels(t)]
        status = f'<a href="{self.url("download", lang)}">{ui["demo_status"]}</a>'
        if public:
            links = " · ".join(f'<a href="{esc(c["url"])}" rel="noopener">{esc(tr(c["name"], lang))}</a>'
                               for c in public)
            return f'<p class="step-note">{ui["demo_get"]} {links}. {status}.</p>'
        return (f'<p class="step-note is-pending">{esc(ui["demo_not_public"].format(v=android.get("version") or ""))} '
                f"{status}.</p>")

    def owner_block(self, lang: str) -> str:
        ui = UI[lang]
        owner = self.site.get("owner", {})
        rows = []
        if owner.get("publisher"):
            # Champs facultatifs (forme, siège, immatriculation, directeur de la publication) : affichés
            # seulement s'ils sont remplis dans site.json ; rien n'est supposé à leur place.
            lines = [f"<strong>{esc(owner['publisher'])}</strong>"]
            for key in ("legal_form", "head_office", "registration"):
                if owner.get(key):
                    lines.append(f"{ui['owner_fields'][key]} : {esc(owner[key])}" if lang == "fr"
                                 else f"{ui['owner_fields'][key]}: {esc(owner[key])}")
            sep = " : " if lang == "fr" else ": "
            if owner.get("publisher_url"):
                shown = re.sub(r"^https?://", "", owner["publisher_url"]).rstrip("/")
                lines.append(f'{ui["website"]}{sep}<a href="{esc(owner["publisher_url"])}" rel="noopener">{esc(shown)}</a>')
            if owner.get("contact_email"):
                mail = esc(owner["contact_email"])
                lines.append(f'{ui["contact"]}{sep}<a href="mailto:{mail}">{mail}</a>')
            if owner.get("publication_director"):
                lines.append(f"{ui['owner_fields']['publication_director']}{sep}{esc(owner['publication_director'])}")
            rows.append(f"<h2>{ui['publisher']}</h2><p>{'<br>'.join(lines)}</p>"
                        f'<p>{ui["publisher_note"]} : <a href="{esc(self.repo)}" rel="noopener">{esc(self.repo)}</a>.</p>'
                        if lang == "fr" else
                        f"<h2>{ui['publisher']}</h2><p>{'<br>'.join(lines)}</p>"
                        f'<p>{ui["publisher_note"]}: <a href="{esc(self.repo)}" rel="noopener">{esc(self.repo)}</a>.</p>')
        host = owner.get("host")
        if host:
            text = esc(host["name"]) + "<br>" + esc(host["address"])
            if host.get("url"):
                text += f'<br><a href="{esc(host["url"])}" rel="noopener">{esc(host["url"])}</a>'
            rows.append(f"<h2>{ui['host']}</h2><p>{text}</p>")
        if not owner.get("publisher") or not host:
            warn("site/data/site.json : éditeur ou hébergeur manquant (bloc owner)")
        return "\n".join(rows)

    def privacy_policy(self, lang: str) -> str:
        name = "PRIVACY.md" if lang == "en" else f"PRIVACY.{lang}.md"
        src = REPO / "docs" / name
        if not src.exists():
            raise SystemExit(f"politique de confidentialité introuvable : {src}")
        return markdown_to_html(src.read_text(encoding="utf-8"))

    def brand_assets(self, lang: str) -> str:
        """Fiches du kit de marque : aperçu clair et sombre, liens SVG et PNG."""
        ui = UI[lang]
        items = [
            ("logo-horizontal", ui["brand_horizontal"], 450, 92),
            ("logo-stacked", ui["brand_stacked"], 460, 205),
            ("logo-symbol", ui["brand_symbol"], 150, 100),
            ("app-icon", ui["brand_icon"], 512, 512),
            (f"banner-{lang}", ui["brand_banner"], 1280, 380),
        ]
        out = ['<div class="brand-grid">']
        for base, label, w, h in items:
            cells = []
            for theme in ("light", "dark"):
                svg = f"/assets/brand/{base}-{theme}.svg"
                png = f"/assets/brand/{base}-{theme}.png"
                theme_label = ui["theme_light"] if theme == "light" else ui["theme_dark"]
                cells.append(
                    f'<div class="swatch-cell theme-{theme}"><img src="{svg}" alt="{esc(label)}, {esc(theme_label)}" '
                    f'width="{w}" height="{h}" loading="lazy" decoding="async">'
                    f'<p><span class="k">{esc(theme_label)}</span> <a href="{svg}" download>SVG</a> · '
                    f'<a href="{png}" download>PNG</a></p></div>')
            out.append(f'<article class="brand-item brand-{base.split("-")[0]} reveal"><h3>{esc(label)}</h3>'
                       f'<div class="brand-pair">{"".join(cells)}</div></article>')
        social = f"/assets/brand/social-preview-{lang}.png"
        out.append(f'<article class="brand-item brand-social reveal"><h3>{esc(ui["brand_social"])}</h3>'
                   f'<div class="swatch-cell"><img src="{social}" alt="{esc(ui["brand_social"])}" width="1280" '
                   f'height="640" loading="lazy" decoding="async"><p><a href="/assets/brand/social-preview-{lang}.svg" download>SVG</a> · '
                   f'<a href="{social}" download>PNG</a></p></div></article>')
        out.append("</div>")
        return "\n".join(out)

    def palette(self, lang: str) -> str:
        names = {
            "deep_space": "Deep Space", "photon_blue": "Photon Blue", "spectrum": "Spectrum",
            "verified": "Verified", "light_surface": "Light Surface", "light_ink": "Light Ink",
            "light_accent": "Light Accent", "muted_dark": "Muted Dark", "muted_light": "Muted Light",
            "warning": "Warning",
        }
        pal = load_json(REPO / "assets" / "palette.json")
        items = []
        for key, hexa in pal.items():
            # Pastille en SVG : l'attribut fill n'est pas un style en ligne, la CSP l'admet.
            items.append(
                f'<li><svg class="chip" viewBox="0 0 40 40" width="40" height="40" aria-hidden="true" focusable="false">'
                f'<rect x="0.5" y="0.5" width="39" height="39" rx="9" fill="{esc(hexa)}" stroke="currentColor" stroke-opacity=".25"/></svg>'
                f'<span class="chip-name">{esc(names.get(key, key))}</span> <code>{esc(hexa)}</code></li>')
        return '<ul class="palette">' + "".join(items) + "</ul>"

    def breadcrumb(self, lang: str) -> str:
        t = self.site["i18n"][lang]
        if self.page_id == "home":
            return ""
        return (f'<nav class="breadcrumb" aria-label="{esc(t["breadcrumb_label"])}"><ol>'
                f'<li><a href="{self.url("home", lang)}">{esc(t["nav"]["home"])}</a></li>'
                f'<li><span aria-current="page">{esc(t["nav"][self.page_id])}</span></li></ol></nav>')

    def video(self, lang: str) -> str:
        """Emplacement de la vidéo de démonstration : rien tant que le fichier n'existe pas."""
        v = self.site.get("video") or {}
        name = v.get("file")
        if not name or not (STATIC / "video" / name).exists():
            return ""
        ui = UI[lang]
        poster = f' poster="/assets/video/{esc(v["poster"])}"' if v.get("poster") else ""
        track = ""
        cap = (v.get("captions") or {}).get(lang)
        if cap and (STATIC / "video" / cap).exists():
            track = (f'<track kind="captions" src="/assets/video/{esc(cap)}" srclang="{lang}" '
                     f'label="{esc(ui["captions"])}" default>')
        return (f'<section class="section video-band" aria-labelledby="video-title"><div class="wrap narrow">'
                f'<h2 id="video-title">{ui["video_title"]}</h2>'
                f'<details class="video-gate"><summary><span class="warning-inline">{ui["video_warning"]}</span>'
                f'<span class="button ghost">{ui["video_show"]}</span></summary>'
                f'<video controls preload="none" playsinline width="{int(v.get("width", 1280))}" '
                f'height="{int(v.get("height", 720))}"{poster}>'
                f'<source src="/assets/video/{esc(name)}" type="{esc(v.get("type", "video/mp4"))}">{track}'
                f'</video></details></div></section>')

    def film(self, ident: str, lang: str) -> str:
        """Section d'un film de films.json : lecteur natif sans lecture automatique ni script,
        sous-titres de la langue, transcription tirée du .vtt. Rien si le site est construit sans
        --media."""
        if ident not in self.film_specs:
            raise SystemExit(f"film inconnu dans films.json : {ident}")
        film = self.films.get(ident)
        if film is None:
            return ""
        placed = self.films_on_page.setdefault((self.page_id, lang), [])
        if any(f["id"] == ident for f in placed):
            raise SystemExit(f"film {ident} placé deux fois sur la page {self.page_id} ({lang})")
        placed.append(film)
        files = film["files"][lang]
        w, h = int(film["width"]), int(film["height"])
        src = f"/media/{esc(files['video'])}"
        video = (f'<video controls preload="none" playsinline poster="/assets/film/{esc(files["poster"])}" '
                 f'width="{w}" height="{h}" aria-labelledby="{ident}-title">'
                 f'<source src="{src}" type="video/mp4">'
                 f'<track kind="captions" src="/assets/film/{esc(files["captions"])}" srclang="{lang}" '
                 f'label="{esc(UI[lang]["captions"])}" default>'
                 f'<p>{esc(tr(self.film_labels["fallback"], lang))} <a href="{src}" download>{esc(files["video"])}</a></p>'
                 f'</video>')
        paras = "".join(f"<p>{esc(p)}</p>" for p in transcript_paragraphs(self.film_cues[(ident, lang)]))
        transcript = (f'<details class="film-transcript"><summary>{esc(tr(self.film_labels["transcript"], lang))}</summary>'
                      f'<div class="film-transcript-text">{paras}</div></details>')
        more = film.get("more")
        more_link = (f' <a class="more" href="{self.url(more["page"], lang)}">{esc(tr(more["text"], lang))}</a>'
                     if more else "")
        head = (f'<h2 id="{ident}-title" class="reveal">{esc(tr(film["title"], lang))}</h2>'
                f'<p class="section-lead reveal">{esc(tr(film["description"], lang))}{more_link}</p>')
        frame = f'<div class="film-frame">{video}</div>'
        if files.get("youtube"):
            # Le même film sur YouTube : un lien simple, sans lecteur intégré ni script de YouTube.
            frame += (f'<p class="film-elsewhere"><a href="{esc(files["youtube"])}" rel="noopener">'
                      f'{esc(tr(self.film_labels["youtube"], lang))}</a></p>')
        if h > w:
            # Film vertical : le texte et la transcription à côté du lecteur, à sa taille de téléphone.
            return (f'<section class="section film-section film-portrait" id="{ident}" aria-labelledby="{ident}-title">'
                    f'<div class="wrap film-grid"><div class="film-text">{head}{transcript}</div>'
                    f'<div class="film-side">{frame}</div></div></section>')
        return (f'<section class="section film-section" id="{ident}" aria-labelledby="{ident}-title"><div class="wrap">'
                f'<div class="film-head">{head}</div><div class="film">{frame}{transcript}</div></div></section>')

    def film_ld(self, film: dict, lang: str) -> dict:
        files = film["files"][lang]
        same = {"sameAs": [files["youtube"]]} if files.get("youtube") else {}
        return {"@type": "VideoObject", "@id": f"{self.domain}{self.url(self.page_id, lang)}#{film['id']}",
                "name": meta_text(tr(film["title"], lang), lang),
                "description": meta_text(tr(film["description"], lang), lang),
                "thumbnailUrl": f"{self.domain}/assets/film/{files['poster']}",
                "uploadDate": film["published"], "duration": iso_duration(film["duration_seconds"]),
                "contentUrl": f"{self.domain}/media/{files['video']}", "encodingFormat": "video/mp4",
                "inLanguage": lang,
                "transcript": meta_text(" ".join(text for _, _, text in self.film_cues[(film["id"], lang)]), lang),
                "publisher": {"@id": f"{self.domain}/#aprogsys"}, **same}

    def og_video(self, page_id: str, lang: str) -> str:
        """Balises Open Graph du premier film de la page (l'image de partage reste og:image)."""
        placed = self.films_on_page.get((page_id, lang))
        if not placed:
            return ""
        film = placed[0]
        url = f"{self.domain}/media/{film['files'][lang]['video']}"
        return "\n".join([f'<meta property="og:video" content="{esc(url)}">',
                          f'<meta property="og:video:secure_url" content="{esc(url)}">',
                          '<meta property="og:video:type" content="video/mp4">',
                          f'<meta property="og:video:width" content="{int(film["width"])}">',
                          f'<meta property="og:video:height" content="{int(film["height"])}">'])

    # Planches, graphiques, tableaux

    def plate(self, lang: str) -> str:
        """Une vraie trame FF1 (capture de l'application en train d'émettre), annotée comme une planche."""
        labels = {
            "en": ["Corner markers: the receiver finds the frame", "Header band: profile and frame identity",
                   "Side rulers: the receiver re-aligns each row", "Data cells: blocks protected by LDPC codes"],
            "fr": ["Marqueurs de coin : le récepteur trouve la trame", "Bandeau : profil et identité de la trame",
                   "Règles latérales : le récepteur recale chaque rangée", "Cellules de données : blocs protégés par codes LDPC"],
        }[lang]
        alt = tr(self.media["frame-ff1"]["alt"], lang)
        marks = "".join(f'<li class="pl pl-{i + 1}"><span class="pl-n">{i + 1}</span>{esc(t)}</li>' for i, t in enumerate(labels))
        return (f'<figure class="plate"><div class="plate-img">'
                f'<picture><source type="image/webp" srcset="/assets/img/frame-ff1.webp">'
                f'<img src="/assets/img/frame-ff1.png" alt="{esc(alt)}" width="1200" height="638" loading="lazy" decoding="async"></picture>'
                f'<span class="pin pin-1" aria-hidden="true">1</span><span class="pin pin-2" aria-hidden="true">2</span>'
                f'<span class="pin pin-3" aria-hidden="true">3</span><span class="pin pin-4" aria-hidden="true">4</span></div>'
                f'<ol class="plate-legend">{marks}</ol></figure>')

    def chart(self, ident: str, lang: str) -> str:
        fr = lang == "fr"
        if ident == "h":
            rows = [(("Une caméra" if fr else "One camera"), [17.62, 15.47, 15.47, 23.02], "c1"),
                    (("Deux caméras" if fr else "Two cameras"), [15.41, 15.75, 15.46, 16.16], "c2")]
            label = ("Séance H : temps jusqu'au fichier de 12 Mio vérifié, 4 essais par condition" if fr else
                     "Session H: time to the verified 12 MiB file, 4 trials per condition")
            svg = dot_plot(rows, 14, 24, 2, "s", label, fr)
            src = self.report_url("H_seance")
            cap = ("Séance H, 10 décembre 2026 : temps depuis l'origine de la mesure jusqu'au fichier de 12 Mio vérifié sur le téléphone. "
                   "Points : essais comptés ; trait : médiane." if fr else
                   "Session H, 10 December 2026: time from the start of the measurement to the verified 12 MiB file on the phone. "
                   "Dots: counted trials; bar: median.")
        elif ident == "i":
            rows = [(("Seuil 0,70" if fr else "Threshold 0.70"), [41.3, 41.3, 41.4, 41.5], "c1"),
                    (("Seuil 0,95" if fr else "Threshold 0.95"), [43.6, 59.6, 72.1, 75.2], "c2")]
            label = ("Séance I : temps jusqu'au fichier à 64 cm en 1280 × 720, selon le seuil du récepteur" if fr else
                     "Session I: time to the file at 64 cm in 1280 × 720, by receiver threshold")
            svg = dot_plot(rows, 30, 80, 10, "s", label, fr)
            src = self.report_url("I_seance")
            cap = ("Séance I, 11 décembre 2026, à environ 64 cm, capture 1280 × 720, décodage en temps réel sur le téléphone. "
                   "0,70 est le réglage par défaut depuis le 12 décembre." if fr else
                   "Session I, 11 December 2026, at about 64 cm, 1280 × 720 capture, real-time decoding on the phone. "
                   "0.70 is the default since 12 December.")
        else:
            raise SystemExit(f"graphique inconnu : {ident}")
        link = "Rapport" if fr else "Report"
        return (f'<figure class="chart">{svg}<figcaption><span class="tag tag-measured">{"Mesure" if fr else "Measured"}</span> '
                f'{esc(cap)} <a href="{src}" rel="noopener">{link}</a></figcaption></figure>')

    def conversions(self, lang: str) -> str:
        """Durées calculées sur les deux chemins où l'utilisateur attend vraiment : page web vers
        téléphone, et temps réel sur le téléphone. Le décodage hors ligne n'y figure pas : sa durée
        filmée ne dit pas quand le fichier est disponible."""
        fr = lang == "fr"
        files = [(("Photo, 3 Mio" if fr else "Photo, 3 MiB"), 3 * 1024),
                 (("Document, 8 Mio" if fr else "Document, 8 MiB"), 8 * 1024),
                 (("Vidéo, 30 Mio" if fr else "Video, 30 MiB"), 30 * 1024)]
        rates = [((("Page web vers téléphone" if fr else "Web page to phone"), ("214 à 237" if fr else "214 to 237"), (214, 237)),
                  "WEB_premiers_essais"),
                 ((("Temps réel sur le téléphone, réglage de laboratoire" if fr else "Real time on the phone, laboratory setting"),
                   ("534 à 797" if fr else "534 to 797"), (534, 797)),
                  "H_seance")]

        def secs(kib: float, r: float) -> str:
            t = kib / r
            v = f"{t:.1f}" if t < 10 else f"{t:.0f}"
            return v.replace(".", ",") if fr else v

        unit = "Kio/s" if fr else "KiB/s"
        file_head = "Fichier" if fr else "File"
        head = (f'<tr><th scope="col">{file_head}</th>'
                + "".join(f'<th scope="col">{esc(n)}<span>{esc(r)} {unit}</span></th>' for (n, r, _), _ in rates)
                + "</tr>")
        small = ("Fichier de réglages, 200 Kio" if fr else "Settings file, 200 KiB")
        small_txt = ("quelques secondes, surtout pour viser et accepter" if fr else "a few seconds, mostly aiming and accepting")
        body = [f'<tr><th scope="row">{esc(small)}</th><td colspan="{len(rates)}" data-label="">{esc(small_txt)}</td></tr>']
        for name, kib in files:
            cells = []
            for (n, _, (a, b)), _ in rates:
                cells.append(f'<td data-label="{esc(n)}">{secs(kib, b)} {"à" if fr else "to"} {secs(kib, a)} s</td>')
            body.append(f'<tr><th scope="row">{esc(name)}</th>{"".join(cells)}</tr>')
        notes = []
        for (n, _, _), rep in rates:
            url = self.report_url(rep)
            notes.append(f'<a href="{url}" rel="noopener">{esc(n)}</a>')
        cap = (("Durées CALCULÉES à partir des débits mesurés (taille divisée par le débit), sans compter la mise en place, "
                "la visée ni l'accord. Débits : ") if fr else
               ("Durations CALCULATED from the measured rates (size divided by rate), not counting set-up, aiming or "
                "accepting the file. Rates: "))
        return (f'<figure class="conversions"><table><thead>{head}</thead><tbody>{"".join(body)}</tbody></table>'
                f'<figcaption>{esc(cap)}{", ".join(notes)}.</figcaption></figure>')

    def compare(self, mode: str, lang: str) -> str:
        data = load_json(DATA / "compare.json")
        methods = data["methods"] if mode == "full" else [m for m in data["methods"] if m["id"] in ("vq", "wifi", "bt", "usb", "qr")]
        rows = data["rows"] if mode == "full" else [r for r in data["rows"] if r.get("short")]
        lab = data["labels"]
        head = '<tr><th scope="col"></th>' + "".join(
            f'<th scope="col" class="{"is-vq" if m["id"] == "vq" else ""}">{esc(tr(m["name"], lang))}</th>' for m in methods) + "</tr>"
        body = []
        for r in rows:
            cells = []
            for m in methods:
                v = r["values"][m["id"]]
                cls = "is-vq" if m["id"] == "vq" else ""
                if isinstance(v, str) and v in lab:
                    good = r.get("good")
                    tone = "" if good is None or v == "v" else (" ok" if v == good else " ko")
                    cells.append(f'<td class="{cls} cmp-{v}{tone}"><span class="cmp-mark" aria-hidden="true"></span>{esc(tr(lab[v], lang))}</td>')
                else:
                    cells.append(f'<td class="{cls} cmp-text">{esc(tr(v, lang))}</td>')
            body.append(f'<tr><th scope="row">{esc(tr(r["label"], lang))}</th>{"".join(cells)}</tr>')
        caption = ("Comparaison des moyens de passer un fichier" if lang == "fr" else "How the usual ways of moving a file compare")
        return (f'<div class="compare compare-{mode}" tabindex="0" role="region" aria-label="{esc(caption)}"><table>'
                f'<caption class="visually-hidden">{esc(caption)}</caption><thead>{head}</thead>'
                f'<tbody>{"".join(body)}</tbody></table></div>'
                f'<p class="swipe-hint">{"Faites défiler le tableau de côté pour voir les autres moyens." if lang == "fr" else "Scroll the table sideways to see the other methods."}</p>')

    def stay(self, lang: str) -> str:
        t = self.site["i18n"][lang]
        return (f'<aside class="stay" aria-label="{esc(t["stay_title"])}"><div class="wrap stay-row">'
                f'<p><strong>{esc(t["stay_title"])}.</strong> {esc(t["stay_text"])}</p>'
                f'<p class="stay-links"><a class="pill" href="{self.repo}" rel="noopener">{esc(t["stay_star"])}</a>'
                f'<a class="pill" href="{self.repo}/releases" rel="noopener">{esc(t["stay_watch"])}</a></p></div></aside>')

    def sender_zone(self, lang: str, lazy: bool) -> str:
        """Zone d'émission commune à l'accueil et à la page Essayer : avertissement court, fichier de
        démonstration, composant <vorqalux-sender> (dépôt, « Choisir un fichier » et commandes du
        lecteur sont dans le composant),
        repli, et où obtenir l'application qui reçoit. Sur l'accueil (lazy), le script du composant
        n'est chargé par site.js qu'à l'approche de la zone ou à la première interaction.
        Vitesse : le site coche d'avance « Rapide » (attribut speed="fast", décision du propriétaire
        du 2026-12-20 : le signal le plus rapide en avant par défaut) ; « Standard » reste au choix
        du visiteur, et le défaut du composant lui-même (sans attribut) reste « Standard »."""
        fr = lang == "fr"
        zid = ("envoyer" if fr else "send")
        attrs = ""
        if self.sender and lazy:
            attrs = ' data-src="/demo/vorqalux-sender.js"'
        if self.sender:
            fb_title = "Chargement de l'émetteur…" if fr else "Loading the sender…"
            fb_text = ("L'émetteur s'affiche ici dans un instant. Il a besoin de JavaScript et de WebAssembly."
                       if fr else "The sender appears here in a moment. It needs JavaScript and WebAssembly.")
        else:
            fb_title = ("L'émetteur web n'est pas encore installé sur ce site." if fr
                        else "The web sender is not installed on this site yet.")
            fb_text = ("Une fois installé, il apparaîtra dans ce cadre ; l'émission ne démarrera qu'à votre demande."
                       if fr else "Once it is, it will appear in this frame; the emission starts only when you ask for it.")
        get_app = (f'Pour recevoir : l\'application VORQALUX pour Android ou iPhone, <a href="{self.url("download", lang)}">où l\'obtenir</a>. '
                   "L'émetteur ne reçoit rien du téléphone : regardez le téléphone pour savoir quand le fichier est arrivé."
                   if fr else
                   f'To receive: the VORQALUX application for Android or iPhone, <a href="{self.url("download", lang)}">where to get it</a>. '
                   "The sender receives nothing back from the phone: look at the phone to know when the file has arrived.")
        speed_note = ("La vitesse « Rapide » est cochée d'avance : elle demande une caméra capable de la lire. "
                      "Si la réception ne démarre pas, arrêtez l'envoi, choisissez de nouveau le fichier et cochez « Standard »."
                      if fr else
                      "The Fast speed is ticked in advance: it needs a camera able to read it. "
                      "If receiving does not start, stop sending, choose the file again and tick Standard.")
        # « Choisir un fichier » est dans le composant lui-même : le site ne garde que le fichier de
        # démonstration, au-dessus de l'écran, et le dépôt d'un fichier autour de l'écran.
        return (f'<div class="sender-zone" id="{zid}">'
                f'<div class="sender-actions">{self.demo_file(lang)}</div>'
                f'<p class="demo-state" id="demo-state" aria-live="polite" hidden></p>'
                f'<div class="demo-stage"><div class="demo-frame" data-component="vorqalux-sender"{attrs}>'
                f'<vorqalux-sender lang="{lang}" speed="fast"></vorqalux-sender>'
                f'<div class="demo-fallback" id="demo-fallback" role="status">'
                f'<p class="demo-fallback-title">{esc(fb_title)}</p><p>{esc(fb_text)}</p>'
                f'<noscript><p>{"L’émetteur a besoin de JavaScript et de WebAssembly." if fr else "The sender needs JavaScript and WebAssembly."}</p></noscript>'
                f'</div></div><span class="tv-stand" aria-hidden="true"></span></div>'
                f'<p class="fine sender-get">{esc(speed_note)}</p>'
                f'<p class="fine sender-get">{get_app}</p></div>')

    def demo_file(self, lang: str) -> str:
        dm = self.site.get("demo_media") or {}
        f = STATIC / "demo-media" / (dm.get("file") or "")
        if not dm.get("file") or not f.is_file():
            return ""
        if f.stat().st_size > dm.get("max_bytes", 1048576):
            raise SystemExit(f"fichier de démonstration trop lourd : {f.stat().st_size} octets")
        label = "Envoyer le fichier de démonstration" if lang == "fr" else "Send the demo file"
        desc = (dm.get("description") or {}).get(lang)
        size = f.stat().st_size / 1024
        unit = "Kio" if lang == "fr" else "KiB"
        note = f"{esc(dm.get('name', f.name))} : {esc(desc)}" if desc and lang == "fr" else (
            f"{esc(dm.get('name', f.name))}: {esc(desc)}" if desc else f"{esc(dm.get('name', f.name))}, {size:.0f} {unit}")
        return (f'<p class="demo-file"><button class="button primary demo-file-btn" type="button" '
                f'data-src="/demo-media/{esc(f.name)}" data-name="{esc(dm.get("name", f.name))}" hidden>{label}</button> '
                f'<span class="muted">{note}</span></p>')

    # Scènes animées (static/js/scenes.js) : nom de scène, dessin fixe de repli, texte pour lecteurs d'écran.
    SCENES = {
        "pc-phone": ("pc-phone", "Un écran d'ordinateur envoie un fichier par la lumière à un téléphone",
                     "A computer screen sends a file by light to a phone"),
        "phone-phone": ("phone-phone", "Un téléphone envoie un fichier par la lumière à un autre téléphone",
                        "A phone sends a file by light to another phone"),
        "phone-webcam": ("phone-phone", "Un téléphone envoie un fichier à la webcam d'un ordinateur portable",
                         "A phone sends a file to the webcam of a laptop"),
        "web-phone": ("web-phone", "Une page web envoie un fichier par la lumière à un téléphone",
                      "A web page sends a file by light to a phone"),
        "kiosk-phone": ("kiosk", "Une borne envoie un fichier aux téléphones des passants",
                        "A kiosk sends a file to the phones of passers-by"),
        "airgap-phone": ("airgap", "Un poste tenu hors réseau envoie un fichier à un téléphone",
                         "A workstation kept off the network sends a file to a phone"),
        "one-to-many": ("room", "Un écran envoie le même fichier à plusieurs récepteurs à la fois",
                        "One screen sends the same file to several receivers at once"),
        "glasses": ("glasses", "Un écran envoie un fichier à des lunettes connectées",
                    "A screen sends a file to connected glasses"),
        "headset": ("headset", "Un écran envoie un fichier à un casque de réalité virtuelle",
                    "A screen sends a file to a virtual reality headset"),
    }

    def scene(self, name: str, lang: str, small: bool = False) -> str:
        if name not in self.SCENES:
            raise SystemExit(f"scène inconnue : {name}")
        fallback, fr_txt, en_txt = self.SCENES[name]
        cls = "anim-scene small" if small else "anim-scene"
        return (f'<figure class="{cls}" data-scene="{name}" role="img" aria-label="{esc(fr_txt if lang == "fr" else en_txt)}">'
                f'<canvas aria-hidden="true"></canvas><div class="scene-static" aria-hidden="true">{vignette(fallback)}</div></figure>')

    def libraries(self, lang: str) -> str:
        """Bloc « Deux bibliothèques » : vorqalux-tx et vorqalux-rx, statut lu dans targets.json."""
        fr = lang == "fr"
        rust = next(s for s in self.targets["sdk"] if s["id"] == "rust")
        badge = self.badge(rust["status"], lang)
        ver = f'{"Version" if not fr else "Version"} {esc(rust.get("version") or "")}' if rust.get("version") else ""
        libs = [
            ("@tx", "vorqalux-tx", "émettre" if fr else "emit",
             ("Transforme un fichier en images d'émission : lecture, empreintes, manifeste, code fontaine, trames. "
              "Ne contient aucun code de réception." if fr else
              "Turns a file into the images of an emission: reading, fingerprints, manifest, fountain code, frames. "
              "Holds no reception code."),
             ("Les applications Android, iPhone et de bureau, et l'émetteur web, émettent par elle." if fr
              else "The Android, iPhone and desktop applications, and the web sender, send through it.")),
            ("@rx", "vorqalux-rx", "recevoir" if fr else "receive",
             ("Retransforme des images de caméra en fichier : détection, décodage, stockage persistant, vérification du "
              "SHA-256 avant publication. Ne contient aucun code d'émission." if fr else
              "Turns camera images back into the file: detection, decoding, persistent store, SHA-256 check before "
              "publication. Holds no emission code."),
             ("Les applications Android et iPhone et l'application de bureau (Windows, Linux) reçoivent par elle." if fr
              else "The Android and iPhone applications and the desktop application (Windows, Linux) receive through it.")),
        ]
        cards = []
        for key, name, verb, what, used in libs:
            cards.append(
                f'<article class="lib-card reveal"><p class="lib-verb">{"Pour" if fr else "To"} {verb}</p>'
                f'<h3><code>{name}</code></h3><p>{esc(what)}</p><p class="lib-used">{esc(used)}</p>'
                f'<p class="lib-links"><a href="{esc(self.repo_url(key))}" rel="noopener">{"Le code" if fr else "The code"}</a>'
                f' · <code>{esc(repo_path(key))}</code>'
                f' · <a href="https://crates.io/crates/{name}" rel="noopener">crates.io</a>'
                f' · <a href="https://docs.rs/{name}" rel="noopener">docs.rs</a></p></article>')
        runs = ("Rust 1.85 ou plus récent ; l'espace de travail se construit et passe ses tests sous Windows et Linux. "
                "Crates publiées sur crates.io : cargo add vorqalux-tx vorqalux-rx ; l'API 0.x peut changer à chaque version. "
                "Une interface C expérimentale est publiée en archives." if fr else
                "Rust 1.85 or later; the workspace builds and passes its tests under Windows and Linux. "
                "Crates published on crates.io: cargo add vorqalux-tx vorqalux-rx; the 0.x API may change with any version. "
                "An experimental C interface is published as archives.")
        return (f'<div class="libs"><div class="lib-grid">{"".join(cards)}</div>'
                f'<p class="lib-runs">{badge} {ver}. {esc(runs)} '
                f'<a class="more" href="{self.url("sdk", lang)}">{"La page SDK" if fr else "The SDK page"}</a></p></div>')

    def web_embed(self, lang: str, short: bool) -> str:
        """Parcours en trois étapes pour mettre l'émetteur Web sur son propre site. Les extraits sont
        contrôlés par check.py contre le README du composant (data-check="web-sender")."""
        fr = lang == "fr"
        web = next(s for s in self.targets["sdk"] if s["id"] == "web")
        pkg = web.get("package") or {}
        folder = "/vorqalux/"
        if short:
            txt = ("Trois étapes : télécharger l'archive, copier deux fichiers dans un dossier de votre site, "
                   "coller deux lignes de HTML. Le fichier du visiteur n'est jamais envoyé à votre serveur." if fr else
                   "Three steps: download the archive, copy two files into a folder of your site, paste two "
                   "lines of HTML. The visitor's file is never sent to your server.")
            return (f'<p class="embed-short">{esc(txt)} <a class="more" href="{self.url("developers", lang)}#embed">'
                    f'{"Le pas-à-pas" if fr else "Step by step"}</a></p>')
        if pkg.get("url"):
            step1 = (f'<p><a class="button small primary" href="{esc(pkg["url"])}" rel="noopener">'
                     f'{"Télécharger l’archive" if fr else "Download the archive"}</a></p>'
                     f'<p class="fine">SHA-256 <code class="hash">{esc(pkg.get("sha256") or "")}</code></p>')
        else:
            step1 = ((f'<p>L\'archive se construit depuis le dépôt : <code>bash {esc(repo_path("@build-web"))}</code>, '
                      f'voir <a href="{esc(self.repo_url("@web-sender"))}" rel="noopener"><code>{esc(repo_path("@web-sender"))}</code></a>. '
                      "Elle sera aussi téléchargeable depuis les versions GitHub.</p>") if fr else
                     (f'<p>Build the archive from the repository: <code>bash {esc(repo_path("@build-web"))}</code>, '
                      f'see <a href="{esc(self.repo_url("@web-sender"))}" rel="noopener"><code>{esc(repo_path("@web-sender"))}</code></a>. '
                      "It will also be downloadable from the GitHub releases.</p>"))

        def code(lab: str, lang_cls: str, body: str) -> str:
            return (f'<figure class="code embed-code"><div class="code-bar"><span></span><span></span><span></span>'
                    f'<em>{esc(lab)}</em></div><pre tabindex="0" data-copy data-check="web-sender"><code class="language-{lang_cls}">'
                    f'{esc(body)}</code></pre></figure>')
        a = (f'<script type="module" src="{folder}vorqalux-sender.js"></script>\n'
             f'<vorqalux-sender lang="{lang}"></vorqalux-sender>')
        brochure = "/fichiers/brochure.pdf" if fr else "/files/brochure.pdf"
        b_ = (f'<script type="module" src="{folder}vorqalux-sender.js"></script>\n'
              f'<vorqalux-sender lang="{lang}" src="{brochure}" name="brochure.pdf"></vorqalux-sender>')
        fast = f'<vorqalux-sender lang="{lang}" speed="fast"></vorqalux-sender>'
        css = "vorqalux-sender { height: 70vh; }"
        server = ("AddType application/wasm .wasm\n"
                  "# " + ("si votre site envoie une politique de sécurité du contenu, elle doit permettre :" if fr else
                          "if your site sends a Content-Security-Policy, it must allow:") + "\n"
                  "# script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'")
        t = {
            "s1": "Télécharger l’archive" if fr else "Download the archive",
            "s1b": ("Elle contient le composant (vorqalux-sender.js), son moteur (vorqalux-sender.wasm), une page de "
                    "démonstration, deux pages d'exemple complètes (choose-a-file.html, send-this-file.html), un court "
                    "readme.txt et les licences." if fr else
                    "It holds the component (vorqalux-sender.js), its engine (vorqalux-sender.wasm), a demonstration "
                    "page, two complete example pages (choose-a-file.html, send-this-file.html), a short readme.txt "
                    "and the licences."),
            "s2": "Copier deux fichiers sur votre site" if fr else "Copy two files to your site",
            "s2b": (f"Mettez vorqalux-sender.js et vorqalux-sender.wasm dans un même dossier de votre site, par exemple "
                    f"{folder}, sur le même domaine que vos pages." if fr else
                    f"Put vorqalux-sender.js and vorqalux-sender.wasm in the same folder of your site, for example "
                    f"{folder}, on the same domain as your pages."),
            "s3": "Coller le code" if fr else "Paste the code",
            "s3b": ("Les deux pages d'exemple de l'archive font exactement cela : servez-les depuis votre site pour "
                    "les essayer." if fr else
                    "The two example pages of the archive do exactly this: serve them from your site to try them."),
            "a": "Laisser le visiteur choisir son fichier (choose-a-file.html)" if fr else "Let the visitor choose a file (choose-a-file.html)",
            "b": "Proposer un fichier de votre site (send-this-file.html)" if fr else "Offer one file of your site (send-this-file.html)",
            "fast": ("Facultatif : cocher d'avance la vitesse « Rapide » (« Standard » par défaut ; le visiteur peut la "
                     "changer avant de démarrer)" if fr else
                     "Optional: tick the « Fast » speed in advance (« Standard » by default; the visitor can change it "
                     "before starting)"),
            "css": ("Facultatif, dans votre feuille de style : une hauteur pour le cadre (sans elle : 16:9 sur toute la "
                    "largeur, borné à la fenêtre)" if fr else
                    "Optional, in your stylesheet: a height for the frame (without it: 16:9 over the full width, bounded "
                    "by the window)"),
            "srv": "Côté serveur (Apache)" if fr else "On the server (Apache)",
            "note": ("Le fichier ne quitte jamais le navigateur du visiteur : rien n'est envoyé à votre serveur. "
                     "L'émission ne démarre qu'après un clic du visiteur ; une ligne d'avertissement d'écran clignotant "
                     "accompagne chaque bouton de départ." if fr else
                     "The file never leaves the visitor's browser: nothing is sent to your server. Sending starts only "
                     "after a click from the visitor; a one-line flashing-screen warning stands next to every start button."),
        }
        return (f'<ol class="embed-steps">'
                f'<li><h3>{t["s1"]}</h3><p>{esc(t["s1b"])}</p>{step1}</li>'
                f'<li><h3>{t["s2"]}</h3><p>{esc(t["s2b"])}</p></li>'
                f'<li><h3>{t["s3"]}</h3><p>{esc(t["s3b"])}</p>'
                f'<p class="embed-lab">{t["a"]}</p>{code("index.html", "html", a)}'
                f'<p class="embed-lab">{t["b"]}</p>{code("index.html", "html", b_)}'
                f'<p class="embed-lab">{esc(t["fast"])}</p>{code("index.html", "html", fast)}'
                f'<p class="embed-lab">{esc(t["css"])}</p>{code("site.css", "css", css)}'
                f'<p class="embed-lab">{t["srv"]}</p>{code(".htaccess", "apache", server)}'
                f'<p class="fine">{esc(t["note"])}</p></li></ol>')

    def about_facts(self, lang: str) -> str:
        """Fiche du projet : nombres comptés dans le dépôt à la construction."""
        fr = lang == "fr"
        reports = len(list((REPO / repo_path("@reports")).glob("*.md")))
        adrs = len(list((REPO / repo_path("@adr")).glob("[0-9]*.md")))
        owner = self.site["owner"]
        owner_link = f'<a href="{esc(owner["publisher_url"])}" rel="noopener">{esc(owner["publisher"])}</a>'
        mail = esc(owner["contact_email"])
        mail_link = f'<a href="mailto:{mail}">{mail}</a>'
        raw = {"Éditeur", "Publisher", "Contact"}
        rows = [
            ("Éditeur" if fr else "Publisher", owner_link),
            ("Licence" if fr else "Licence", "Apache 2.0"),
            ("Rapports" if fr else "Reports", (f"{reports} rapports de mesure et d'étude, en français" if fr
                                               else f"{reports} measurement and study reports, in French")),
            ("Décisions" if fr else "Decisions", (f"{adrs} décisions d'architecture consignées" if fr
                                                  else f"{adrs} architecture decision records")),
            ("Contact" if fr else "Contact", mail_link),
        ]
        items = "".join(f'<div class="spec"><dt>{esc(k)}</dt><dd>{v if k in raw else esc(v)}</dd></div>' for k, v in rows)
        return f'<dl class="spec-sheet compact about-facts">{items}</dl>'

    def demo_choice(self, lang: str) -> str:
        dm = self.site.get("demo_media") or {}
        present = bool(dm.get("file")) and (STATIC / "demo-media" / dm["file"]).is_file()
        desc = (dm.get("description") or {}).get(lang)
        if lang == "fr":
            own = "votre propre fichier, déposé sur l'émetteur ou choisi dans une liste. Jusqu'à 32 Mio."
            demo = f"Le fichier de démonstration ({esc(desc)})" if desc else "Le fichier de démonstration"
            return (demo + ", pour un premier essai qui aboutit en quelques secondes, ou " + own
                    if present else "Votre fichier, déposé sur l'émetteur ou choisi dans une liste. Jusqu'à 32 Mio.")
        own = "your own file, dropped on the sender or picked from a list. Up to 32 MiB."
        demo = f"The demo file ({esc(desc)})" if desc else "The demo file"
        return (demo + ", for a first try that ends in seconds, or " + own
                if present else "Your file, dropped on the sender or picked from a list. Up to 32 MiB.")

    # Macros

    def expand(self, text: str, lang: str) -> str:
        def repl(m: re.Match) -> str:
            name, arg, extra = m.group(1), m.group(2), m.group(3)
            simple = {
                "status-grid": self.status_grid, "targets": self.targets_block, "sdk": self.sdk_block,
                "demo-install": self.demo_install, "owner": self.owner_block,
                "privacy-policy": self.privacy_policy, "brand-assets": self.brand_assets,
                "palette": self.palette, "marquee": self.marquee, "breadcrumb": self.breadcrumb,
                "video": self.video, "banner": self.banner, "plate": self.plate,
                "conversions": self.conversions, "stay": self.stay, "demo-file": self.demo_file, "demo-choice": self.demo_choice, "about-facts": self.about_facts,
            }
            if name in simple:
                return simple[name](lang)
            if name == "publisher":
                o = self.site["owner"]
                return f'<a href="{esc(o["publisher_url"])}" rel="noopener">{esc(o["publisher"])}</a>'
            if name == "contact":
                mail = esc(self.site["owner"]["contact_email"])
                return f'<a href="mailto:{mail}">{mail}</a>'
            if name == "scene":
                return self.scene(arg, lang, small=(extra == "small"))
            if name == "libraries":
                return self.libraries(lang)
            if name == "film":
                return self.film(arg, lang)
            if name == "web-embed":
                return self.web_embed(lang, arg == "short")
            if name == "repo-path":
                return esc(repo_path(arg))
            if name == "sender-zone":
                return self.sender_zone(lang, arg == "lazy")
            if name == "url":
                return self.url(arg, lang)
            if name == "report":
                return self.report_url(arg)
            if name == "repo":
                return self.repo_url(arg)
            if name == "diagram":
                return self.diagram(arg, extra or "", lang)
            if name == "shot":
                return self.shot(arg, extra or "", lang)
            if name == "icon":
                return icon(arg)
            if name == "head-art":
                return head_art(arg)
            if name == "vignette":
                return vignette(arg)
            if name == "chart":
                return self.chart(arg, lang)
            if name == "compare":
                return self.compare(arg, lang)
            if name == "hero-art":
                return self.hero_art
            if name == "updated":
                return format_date(self.targets["updated"], lang)
            raise SystemExit(f"macro inconnue : {m.group(0)}")

        return re.sub(r"\{\{([a-z0-9-]+)(?::([^}|]*))?(?:\|([^}]*))?\}\}", repl, text)

    # Données structurées (JSON-LD)

    def organization(self) -> dict:
        owner = self.site["owner"]
        org = {"@type": "Organization", "@id": f"{self.domain}/#aprogsys", "name": owner["publisher"],
               "url": owner["publisher_url"]}
        if owner.get("contact_email"):
            org["email"] = owner["contact_email"]
        return org

    def software_apps(self, lang: str) -> list[dict]:
        apps = []
        specs = {"android": ("Android 8.0+", "UtilitiesApplication"),
                 "windows": ("Windows (x64)", "UtilitiesApplication"),
                 "linux": ("Linux (x86_64)", "UtilitiesApplication"),
                 "macos": ("macOS 10.15+ (Intel), macOS 11+ (Apple Silicon)", "UtilitiesApplication"),
                 "ios": ("iOS 16+", "UtilitiesApplication")}
        for t in self.targets["targets"]:
            if t["id"] not in specs:
                continue
            os_name, cat = specs[t["id"]]
            app = {"@type": "SoftwareApplication", "name": f"VORQALUX ({t['name']})",
                   "operatingSystem": os_name, "applicationCategory": cat,
                   "softwareVersion": t.get("version"),
                   "description": tr(self.summary_of(t), lang),
                   "url": f"{self.domain}{self.url('download', lang)}#{t['id']}",
                   "author": {"@id": f"{self.domain}/#aprogsys"},
                   "license": "https://www.apache.org/licenses/LICENSE-2.0",
                   "isAccessibleForFree": True}
            urls = [c["url"] for c in self.public_channels(t)]
            if urls:
                app["downloadUrl"] = urls[0]
            apps.append(app)
        return apps

    def jsonld(self, lang: str, meta: dict, body: str, standalone: bool) -> str:
        if standalone:
            return ""
        t = self.site["i18n"][lang]
        page_url = self.domain + self.url(self.page_id, lang)
        graph: list[dict] = []
        if self.page_id == "home":
            graph.append({"@type": "WebSite", "@id": f"{self.domain}/#website", "url": page_url,
                          "name": "VORQALUX", "description": meta["description"], "inLanguage": lang,
                          "publisher": {"@id": f"{self.domain}/#aprogsys"}})
            if self.site.get("youtube"):
                # La chaîne est celle du projet VORQALUX (ce site), pas de l'éditeur APROGSYS.
                graph[-1]["sameAs"] = [self.site["youtube"]]
            graph.append(self.organization())
            graph.append({"@type": "SoftwareSourceCode", "name": "VORQALUX", "codeRepository": self.repo,
                          "license": "https://www.apache.org/licenses/LICENSE-2.0",
                          "programmingLanguage": ["Rust", "Kotlin"], "author": {"@id": f"{self.domain}/#aprogsys"},
                          "description": t["footer_line"]})
            graph.extend(self.software_apps(lang))
        else:
            graph.append({"@type": "BreadcrumbList", "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": t["nav"]["home"],
                 "item": self.domain + self.url("home", lang)},
                {"@type": "ListItem", "position": 2, "name": t["nav"].get(self.page_id, meta["title"]),
                 "item": page_url}]})
            if self.page_id == "download":
                graph.extend(self.software_apps(lang))
            if self.page_id == "faq":
                qas = re.findall(r'<details class="qa"[^>]*>\s*<summary>(?:<span class="qa-n">[^<]*</span>)?<h2>(.*?)</h2></summary>\s*'
                                 r'<div class="answer">(.*?)</div>\s*</details>', body, re.S)
                if not qas:
                    raise SystemExit("FAQ : aucune question trouvée pour les données structurées")
                graph.append({"@type": "FAQPage", "mainEntity": [
                    {"@type": "Question", "name": strip_tags(q),
                     "acceptedAnswer": {"@type": "Answer", "text": strip_tags(a)}} for q, a in qas]})
        graph.extend(self.film_ld(f, lang) for f in self.films_on_page.get((self.page_id, lang), []))
        data = {"@context": "https://schema.org", "@graph": graph}
        text = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
        return f'<script type="application/ld+json">{text}</script>'

    # Pages

    def render(self, page_id: str, lang: str, meta: dict, body: str, standalone: bool = False) -> str:
        t = self.site["i18n"][lang]
        langs = self.site["languages"]
        other = [l for l in langs if l != lang][0]
        demo = meta.get("head") == "demo"
        hero = meta.get("hero") == "on"

        if standalone:
            canonical = f"{self.domain}/404.html"
            alternates = ""
            alt_url = "/fr/"
        else:
            canonical = self.domain + self.url(page_id, lang)
            alt_links = [f'<link rel="alternate" hreflang="{l}" href="{self.domain}{self.url(page_id, l)}">'
                         for l in langs]
            alt_links.append(f'<link rel="alternate" hreflang="x-default" '
                             f'href="{self.domain}{self.url(page_id, self.site["default_language"])}">')
            alternates = "\n".join(alt_links)
            alt_url = self.url(page_id, other)

        nav_items = []
        for p in self.site["nav"]:
            current = ' aria-current="page"' if p == page_id else ""
            nav_items.append(f'        <li><a href="{self.url(p, lang)}"{current}>{esc(t["nav"][p])}</a></li>')
        columns = []
        for col, pages in self.site["footer_columns"].items():
            cur = ' aria-current="page"'
            links = "".join(
                f'<li><a href="{self.url(p, lang)}"{cur if p == page_id else ""}>'
                f'{esc(t["nav"][p])}</a></li>' for p in pages)
            columns.append(f'    <nav class="footer-col" aria-label="{esc(t["footer_heads"][col])}">'
                           f'<h2>{esc(t["footer_heads"][col])}</h2><ul>{links}</ul></nav>')

        title = meta["title"]
        page_title = title if page_id == "home" or standalone or "VORQALUX" in title else f"{title} · VORQALUX"
        scripts = [f'<script src="{self.assets["site"]}" defer></script>']
        if hero:
            scripts.append(f'<script src="{self.assets["hero"]}" defer></script>')
        if 'class="anim-scene' in body:
            scripts.append(f'<script src="{self.assets["scenes"]}" defer></script>')
        if demo:
            # Contrat avec le composant d'émission Web (web/sender) : le composant est servi sous /demo/.
            # Le script n'est écrit que si le paquet est copié (--demo) ; sinon le repli reste.
            if self.sender:
                scripts.insert(0, '<script type="module" src="/demo/vorqalux-sender.js"></script>')
            # Récepteur dans le navigateur (prototype expérimental), servi lui aussi sous /demo/ : le script
            # n'est écrit que si le fichier a été copié ; sinon la page garde son texte de repli.
            if self.receiver:
                scripts.insert(1, '<script type="module" src="/demo/vorqalux-receiver.js"></script>')
        keywords = (f'<meta name="keywords" content="{esc(meta["keywords"])}">' if meta.get("keywords") else "")
        sc = self.site.get("search_console") or {}
        verification = (f'<meta name="google-site-verification" content="{esc(sc["meta_content"])}">'
                        if sc.get("meta_content") else "")
        owner = self.site["owner"]
        values = {
            "lang": lang,
            "csp": CSP,
            "page_title": esc(page_title),
            "description": esc(meta["description"]),
            "keywords": keywords,
            "verification": verification,
            "canonical": canonical,
            "alternates": alternates,
            "og_title": esc(title),
            "og_image": f"{self.domain}/assets/brand/social-preview-{lang}.png",
            "og_image_alt": esc(t["tagline"]),
            "og_video": "" if standalone else self.og_video(page_id, lang),
            # Chaîne YouTube du projet : un simple lien sortant dans le pied de page, rien de chargé.
            "youtube_pill": (f' <a class="pill" href="{esc(self.site["youtube"])}" rel="noopener">YouTube</a>'
                             if self.site.get("youtube") else ""),
            "locale": t["locale"],
            "locale_alt": self.site["i18n"][other]["locale"],
            "css_href": self.assets["css"],
            "theme_js": self.assets["theme"],
            "jsonld": self.jsonld(lang, meta, body, standalone),
            "page_id": page_id,
            # Page qui porte l'émetteur : aucun calque décoratif fixe (grain) au-dessus de la trame.
            "body_extra": " has-sender" if 'class="sender-zone"' in body else "",
            "home_url": self.url("home", lang),
            "logo_symbol": self.themed("/assets/brand/logo-symbol-light.svg", "/assets/brand/logo-symbol-dark.svg",
                                       "", 150, 100, "brand-symbol"),
            "logo_horizontal": self.themed("/assets/brand/logo-horizontal-light.svg",
                                           "/assets/brand/logo-horizontal-dark.svg",
                                           "VORQALUX · Data travels as light.", 450, 92, "logo-horizontal", lazy=True),
            "nav_items": "\n".join(nav_items),
            "footer_columns": "\n".join(columns),
            "alt_url": alt_url,
            "alt_lang": other,
            "repo": self.repo,
            "content": body,
            "updated": self.targets["updated"],
            "updated_text": format_date(self.targets["updated"], lang),
            "scripts": "\n".join(scripts),
            "stay": self.stay(lang),
            "copyright_year": str(owner.get("copyright_year", "")),
            "publisher_url": esc(owner.get("publisher_url", self.repo)),
            "publisher": esc(owner.get("publisher", "")),
        }
        for key, value in t.items():
            if isinstance(value, str):
                values[f"t.{key}"] = esc(value)

        def fill(m: re.Match) -> str:
            key = m.group(1)
            if key not in values:
                raise SystemExit(f"variable de gabarit inconnue : {key}")
            return values[key]

        page = add_noopener(re.sub(r"\{\{([a-z_.]+)\}\}", fill, self.base))
        return french_typography(page) if lang == "fr" else page


def add_noopener(page: str) -> str:
    """Ajoute rel="noopener" aux liens sortants qui n'ont pas d'attribut rel."""
    def fix(m: re.Match) -> str:
        tag = m.group(0)
        return tag if " rel=" in tag else tag[:-1] + ' rel="noopener">'
    return re.sub(r'<a\s[^>]*href="https?://[^"]*"[^>]*>', fix, page)


RAW_TAGS = ("script", "style", "code", "pre", "kbd", "samp", "textarea")
UNITS = r"(?:Kio/s|Mio/s|Kio|Mio|Gio|Ko|Mo|Go|octets|ms|s|Hz|cm|px|i/s|secondes|minutes|fonctions|images|%)"


def french_typography(page: str) -> str:
    """Typographie française sur le texte des pages (jamais dans le code, les scripts ni les
    attributs) : espace fine insécable avant ; ? ! et dans les nombres, espace insécable avant :
    et entre un nombre et son unité, à l'intérieur des guillemets, apostrophe typographique."""
    parts = re.split(r"(<[^>]+>)", page)
    depth = 0
    out = []
    for part in parts:
        if part.startswith("<"):
            m = re.match(r"<(/?)([a-zA-Z0-9]+)", part)
            if m and m.group(2).lower() in RAW_TAGS and not part.endswith("/>"):
                depth += -1 if m.group(1) else 1
                depth = max(depth, 0)
            out.append(part)
            continue
        if depth or not part.strip():
            out.append(part)
            continue
        t = part.replace("&#x27;", "'").replace("&#39;", "'")
        t = re.sub(r"(?<=\w)'(?=\w)", "\u2019", t)
        t = re.sub(r" ([;?!])", "\u202f\\1", t)
        t = re.sub(r" :", "\u00a0:", t)
        t = t.replace("« ", "«\u00a0").replace(" »", "\u00a0»")
        t = re.sub(r"(?<=\d) (?=\d{3}(?!\d))", "\u202f", t)
        t = re.sub(r"(?<=\d) (?=" + UNITS + r"(?![\w]))", "\u00a0", t)
        out.append(t)
    return "".join(out)


def strip_tags(fragment: str) -> str:
    text = re.sub(r"<[^>]+>", "", fragment)
    return re.sub(r"\s+", " ", html.unescape(text)).strip()


# --- Markdown minimal (politique de confidentialité) -------------------------------------------


def inline_md(text: str) -> str:
    tokens: list[str] = []

    def keep(s: str) -> str:
        tokens.append(s)
        return f"\x00{len(tokens) - 1}\x00"

    text = re.sub(r"`([^`]+)`", lambda m: keep(f"<code>{esc(m.group(1))}</code>"), text)
    text = re.sub(r"\[([^\]]+)\]\(([^)]+)\)",
                  lambda m: keep(f'<a href="{esc(m.group(2))}" rel="noopener">{esc(m.group(1))}</a>'), text)
    text = re.sub(r"\b([a-z0-9.-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)+)\b",
                  lambda m: keep(f'<a href="mailto:{m.group(1)}">{m.group(1)}</a>'), text)
    text = re.sub(r"(https?://[^\s<]+?)([.,;:]?)(?=\s|$)",
                  lambda m: keep(f'<a href="{esc(m.group(1))}" rel="noopener">{esc(m.group(1))}</a>') + m.group(2), text)
    text = esc(text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", text)
    return re.sub(r"\x00(\d+)\x00", lambda m: tokens[int(m.group(1))], text)


def markdown_to_html(src: str) -> str:
    out: list[str] = []
    para: list[str] = []
    items: list[str] | None = None

    def flush() -> None:
        nonlocal para, items
        if para:
            out.append("<p>" + inline_md(" ".join(para)) + "</p>")
            para = []
        if items is not None:
            out.append("<ul>" + "".join(f"<li>{inline_md(i)}</li>" for i in items) + "</ul>")
            items = None

    for raw in src.replace("\r\n", "\n").split("\n"):
        line = raw.rstrip()
        if line.startswith("# "):
            flush()
            continue
        if line.startswith(("French version:", "Version anglaise :")):
            continue  # le sélecteur de langue du site remplace ce renvoi
        if line.startswith("## "):
            flush()
            out.append(f"<h2>{inline_md(line[3:])}</h2>")
        elif line.startswith("- "):
            if para:
                out.append("<p>" + inline_md(" ".join(para)) + "</p>")
                para = []
            if items is None:
                items = []
            items.append(line[2:].strip())
        elif line.startswith("  ") and items is not None and line.strip():
            items[-1] += " " + line.strip()
        elif not line.strip():
            flush()
        else:
            if items is not None:
                flush()
            para.append(line.strip())
    flush()
    return "\n".join(out)


# --- Lecture des pages -------------------------------------------------------------------------


def read_page(path: Path) -> tuple[dict, str]:
    text = path.read_text(encoding="utf-8")
    head, sep, body = text.partition("\n---\n")
    if not sep:
        raise SystemExit(f"en-tête « --- » manquant : {path}")
    meta = {}
    for line in head.splitlines():
        if line.strip():
            key, _, value = line.partition(":")
            meta[key.strip()] = value.strip()
    for key in ("title", "description"):
        if key not in meta:
            raise SystemExit(f"{path} : champ « {key} » manquant")
    return meta, body


# --- Fichiers annexes -------------------------------------------------------------------------


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def make_ico(png: bytes) -> bytes:
    """Icône .ico à une seule image PNG 32 × 32 (format admis depuis Windows Vista)."""
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", 32, 32, 0, 0, 1, 32, len(png), 6 + 16)
    return header + entry + png


def sitemap(builder: Builder) -> str:
    site = builder.site
    domain = site["domain"].rstrip("/")
    lastmod = builder.targets["updated"]
    # Extension vidéo de Google, seulement si des films sont placés dans les pages.
    video_ns = ' xmlns:video="http://www.google.com/schemas/sitemap-video/1.1"' if any(builder.films_on_page.values()) else ""
    rows = ['<?xml version="1.0" encoding="UTF-8"?>',
            f'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml"{video_ns}>']
    for page in site["pages"]:
        for lang in site["languages"]:
            rows.append("  <url>")
            rows.append(f"    <loc>{domain}{builder.url(page, lang)}</loc>")
            rows.append(f"    <lastmod>{lastmod}</lastmod>")
            for alt in site["languages"]:
                rows.append(f'    <xhtml:link rel="alternate" hreflang="{alt}" href="{domain}{builder.url(page, alt)}"/>')
            rows.append(f'    <xhtml:link rel="alternate" hreflang="x-default" href="{domain}{builder.url(page, site["default_language"])}"/>')
            for film in builder.films_on_page.get((page, lang), []):
                files = film["files"][lang]
                rows += ["    <video:video>",
                         f"      <video:thumbnail_loc>{domain}/assets/film/{xml_escape(files['poster'])}</video:thumbnail_loc>",
                         f"      <video:title>{xml_escape(meta_text(tr(film['title'], lang), lang))}</video:title>",
                         f"      <video:description>{xml_escape(meta_text(tr(film['description'], lang), lang))}</video:description>",
                         f"      <video:content_loc>{domain}/media/{xml_escape(files['video'])}</video:content_loc>",
                         f"      <video:duration>{int(film['duration_seconds'])}</video:duration>",
                         f"      <video:publication_date>{xml_escape(film['published'])}</video:publication_date>",
                         "    </video:video>"]
            rows.append("  </url>")
    rows.append("</urlset>")
    return "\n".join(rows) + "\n"


def htaccess(domain: str, camera_paths: list[str] | None = None, film_files: list[str] | None = None) -> str:
    """Réglages Apache (mutualisé OVH). Le site reste correct si Apache ignore ce fichier : les pages
    portent leur politique de sécurité en balise meta et n'emploient que des liens absolus."""
    host = re.sub(r"^https?://", "", domain).strip("/")
    host_rx = re.escape(host)
    film_block = ""
    if film_files:
        # Films de /media/ : un film remplacé prend un autre nom (films.json), d'où un cache d'un an.
        # Liste exacte des fichiers copiés : le .mp4 de /demo-media/, au nom fixe, n'en profite pas.
        names = "|".join(sorted({Path(n).stem.replace(".", "\\.") for n in film_files}))
        film_block = ('\n  # Films (/media/) : le nom change avec le film, cache d\'un an.\n'
                      f'  <FilesMatch "^({names})\\.mp4$">\n'
                      '    Header set Cache-Control "public, max-age=31536000, immutable"\n'
                      '  </FilesMatch>')
    camera_block = ""
    if camera_paths:
        # Récepteur dans le navigateur : la page Essayer, et elle seule, peut demander la caméra
        # pour le site lui-même. Les sections <If> sont fusionnées en dernier : cet en-tête remplace
        # le réglage général pour ces adresses.
        alt = "|".join(re.escape(p.strip("/")) for p in camera_paths)
        camera_block = (f'\n  <If "%{{REQUEST_URI}} =~ m#^/({alt})/#">\n'
                        f'    Header always set Permissions-Policy "camera=(self), microphone=(), geolocation=()"\n'
                        f'  </If>')
    return f"""# Réglages Apache de {host}, engendrés par site/build.py (ne pas modifier à la main).
Options -Indexes -MultiViews
DirectoryIndex index.html
AddDefaultCharset utf-8
ErrorDocument 404 /404.html

AddType application/wasm .wasm
AddType image/svg+xml .svg
AddType image/webp .webp
AddType text/javascript .js .mjs
AddType application/manifest+json .webmanifest
AddType video/mp4 .mp4
AddType text/vtt .vtt

# Redirections permanentes : http vers https, www.{host} vers {host}. La première ne joue que si
# les trois indices disent http (variable HTTPS, port 80, en-tête d'un mandataire), pour éviter une
# boucle si l'hébergeur termine le TLS en amont.
<IfModule mod_rewrite.c>
  RewriteEngine On
  RewriteCond %{{HTTPS}} !=on
  RewriteCond %{{SERVER_PORT}} ^80$
  RewriteCond %{{HTTP:X-Forwarded-Proto}} !=https
  RewriteRule ^ https://{host}%{{REQUEST_URI}} [L,R=301]
  RewriteCond %{{HTTP_HOST}} ^www\\.{host_rx}$ [NC]
  RewriteRule ^ https://{host}%{{REQUEST_URI}} [L,R=301]
</IfModule>

<IfModule mod_headers.c>
  Header always set Content-Security-Policy "{CSP_HEADER}"
  Header always set X-Content-Type-Options "nosniff"
  Header always set Referrer-Policy "no-referrer"
  Header always set Permissions-Policy "camera=(), microphone=(), geolocation=()"
  Header always set X-Frame-Options "DENY"
  # HTTPS imposé au navigateur pour un an. Envoyé sans condition : chez l'hébergeur, le TLS se
  # termine en amont et %{{HTTPS}} ne vaut jamais « on » ici ; un navigateur ignore cet en-tête
  # reçu en http (RFC 6797, § 8.1), et la réponse http est de toute façon la redirection ci-dessus.
  Header always set Strict-Transport-Security "max-age=31536000"{camera_block}
  # Cache : court pour le HTML, un jour pour les ressources au nom fixe, un an pour les fichiers
  # dont le nom porte une empreinte (site.<empreinte>.css, demo.<empreinte>.js).
  <FilesMatch "\\.(svg|png|webp|jpg|vtt|ico|wasm|js|mjs|css|webmanifest|txt|xml)$">
    Header set Cache-Control "public, max-age=86400"
  </FilesMatch>
  <FilesMatch "\\.[0-9a-f]{{10}}\\.(css|js)$">
    Header set Cache-Control "public, max-age=31536000, immutable"
  </FilesMatch>
  <FilesMatch "\\.html$">
    Header set Cache-Control "no-cache"
  </FilesMatch>
  # Composant d'émission (et de réception) servi sous /demo/ : noms fixes et fichiers liés entre
  # eux (le script charge son module .wasm). Revalidés à chaque visite, sinon un visiteur revenu
  # dans la journée garderait l'ancien script dans la nouvelle page.
  <FilesMatch "^vorqalux-(sender|receiver)[^/]*\\.(js|wasm|txt)$">
    Header set Cache-Control "no-cache"
  </FilesMatch>{film_block}
</IfModule>

<IfModule mod_deflate.c>
  AddOutputFilterByType DEFLATE text/html text/css text/javascript application/javascript text/plain text/vtt
  AddOutputFilterByType DEFLATE image/svg+xml application/xml text/xml application/json
  AddOutputFilterByType DEFLATE application/manifest+json application/wasm
</IfModule>
"""


def webmanifest(site: dict) -> str:
    data = {
        "name": "VORQALUX",
        "short_name": "VORQALUX",
        "description": "Data travels as light. Open optical file transfer, from a screen to a camera.",
        "lang": site["default_language"],
        "start_url": "/",
        "scope": "/",
        "display": "browser",
        "background_color": "#071827",
        "theme_color": "#071827",
        "icons": [
            {"src": "/favicon.svg", "type": "image/svg+xml", "sizes": "any"},
            {"src": "/assets/img/icon-192.png", "type": "image/png", "sizes": "192x192"},
            {"src": "/assets/img/icon-512.png", "type": "image/png", "sizes": "512x512"},
        ],
    }
    return json.dumps(data, ensure_ascii=False, indent=2) + "\n"


def fingerprint(src: Path, dest_dir: Path) -> str:
    """Copie src sous un nom qui porte son empreinte ; rend le nom écrit."""
    digest = hashlib.sha256(src.read_bytes()).hexdigest()[:10]
    name = f"{src.stem}.{digest}{src.suffix}"
    dest_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest_dir / name)
    return name


def copy_demo(sources: list[Path], dist: Path) -> None:
    """Copie un ou plusieurs dossiers de distribution (émetteur, récepteur) vers dist/demo/."""
    dest = dist / "demo"
    found = set()
    for src in sources:
        if not src.is_dir():
            raise SystemExit(f"--demo : dossier introuvable : {src}")
        names = {p.name for p in src.iterdir()}
        comps = names & {"vorqalux-sender.js", "vorqalux-receiver.js"}
        if not comps:
            raise SystemExit(f"--demo : ni vorqalux-sender.js ni vorqalux-receiver.js dans {src} (contrat de la démonstration)")
        if not any(n.endswith(".wasm") for n in names):
            warn(f"--demo : aucun fichier .wasm à la racine de {src}")
        texts = [f.read_bytes() for f in src.rglob("*") if f.is_file() and f.suffix in (".js", ".html", ".css", ".json")]
        for f in sorted(src.rglob("*")):
            if not f.is_file():
                continue
            rel = f.relative_to(src)
            if rel.as_posix() != rel.as_posix().lower():
                # Dépôt SFTP : noms en ASCII minuscule. Un fichier qu'aucun script ni page du paquet
                # ne nomme (notice de licence) est copié sous son nom en minuscules ; sinon, arrêt.
                if any(f.name.encode() in t for t in texts):
                    raise SystemExit(f"--demo : {rel} porte des majuscules et est cité par le paquet ; "
                                     "à renommer dans sa distribution")
                warn(f"--demo : {rel} copié sous le nom {rel.as_posix().lower()}")
                rel = Path(rel.as_posix().lower())
            target = dest / rel
            if target.exists():
                if target.read_bytes() != f.read_bytes():
                    raise SystemExit(f"--demo : {f.relative_to(src)} existe déjà avec un autre contenu ; "
                                     "renommer l'un des deux fichiers dans sa distribution")
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(f, target)
        found |= comps
        print(f"démonstration copiée : {src} -> {dest}")
    if "vorqalux-sender.js" not in found:
        raise SystemExit("--demo : aucun des dossiers ne contient vorqalux-sender.js (contrat de la démonstration)")


def load_films(langs: list[str]) -> tuple[dict, list[dict], dict]:
    """Lit data/films.json et vérifie chaque film déclaré : champs, noms de fichiers, sous-titres
    présents dans static/film/ (les affiches, images binaires, vivent hors dépôt avec les films).
    Rend (libellés, films, répliques par (film, langue))."""
    data = load_json(DATA / "films.json")
    films = data.get("films") or []
    errors = []
    cues = {}
    seen = set()
    for film in films:
        ident = film.get("id", "?")
        where = f"films.json, film {ident}"
        if not re.fullmatch(r"[a-z0-9-]+", ident) or ident in seen:
            errors.append(f"{where} : identifiant absent, invalide ou en double")
        seen.add(ident)
        for key in ("published", "width", "height", "duration_seconds", "files", "title", "description"):
            if key not in film:
                errors.append(f"{where} : champ {key} manquant")
        if errors:
            continue
        # Date et heure avec fuseau (ISO 8601), comme le recommande Google pour uploadDate.
        if not re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}[+-]\d{2}:\d{2}", film["published"]):
            errors.append(f"{where} : published attendu sous la forme AAAA-MM-JJThh:mm:ss+hh:mm")
        for lang in langs:
            files = film["files"].get(lang)
            if not files or lang not in film["title"] or lang not in film["description"]:
                errors.append(f"{where} : fichiers, titre ou description {lang} manquant")
                continue
            for key, ext in (("video", ".mp4"), ("poster", ".jpg"), ("captions", ".vtt")):
                name = files.get(key) or ""
                if not re.fullmatch(r"[a-z0-9._-]+" + re.escape(ext), name):
                    errors.append(f"{where} : {key} {lang} « {name} » (nom en ASCII minuscule, {ext} attendu)")
                elif key == "captions" and not (STATIC / "film" / name).is_file():
                    errors.append(f"{where} : {name} absent de site/static/film/")
            yt = files.get("youtube")
            if yt is not None and not re.fullmatch(r"https://(www\.youtube\.com/watch\?v=|youtu\.be/)[A-Za-z0-9_-]{11}", yt):
                errors.append(f"{where} : youtube {lang} attendu sous la forme https://www.youtube.com/watch?v=… ({yt!r})")
            if not errors:
                cues[(ident, lang)] = read_vtt(STATIC / "film" / files["captions"])
    if errors:
        raise SystemExit("Films invalides :\n- " + "\n- ".join(errors))
    return data.get("labels") or {}, films, cues


def check_media(src: Path, films: list[dict]) -> list[Path]:
    """Vérifie les films déclarés (.mp4 et affiches .jpg, hors dépôt) dans le dossier --media,
    AVANT que dist/ soit effacé : un dossier ou un fichier absent, ou une durée ou une taille qui
    diffère de films.json, arrête la construction sans toucher à la précédente. Rend les .mp4 à
    copier."""
    if not src.is_dir():
        raise SystemExit(f"--media : dossier introuvable : {src}")
    found = []
    for film in films:
        for lang, files in film["files"].items():
            f = src / files["video"]
            if not f.is_file():
                raise SystemExit(f"--media : {files['video']} (film {film['id']}, {lang}) absent de {src}")
            if not (src / files["poster"]).is_file():
                raise SystemExit(f"--media : affiche {files['poster']} (film {film['id']}, {lang}) absente de {src}")
            info = mp4_info(f)
            if info["duration"] is None or abs(info["duration"] - film["duration_seconds"]) >= 1:
                raise SystemExit(f"--media : {f.name} dure {info['duration']} s, films.json dit {film['duration_seconds']} s")
            if (info["width"], info["height"]) != (film["width"], film["height"]):
                raise SystemExit(f"--media : {f.name} mesure {info['width']} × {info['height']}, "
                                 f"films.json dit {film['width']} × {film['height']}")
            if not info["faststart"]:
                warn(f"--media : {f.name} a son index (moov) après les données : la lecture attendra "
                     "plus longtemps (réencoder avec -movflags +faststart)")
            found.append(f)
    return found


def copy_media(files: list[Path], dist: Path) -> list[str]:
    """Copie vers dist/media/ les films vérifiés par check_media()."""
    dest = dist / "media"
    dest.mkdir(parents=True, exist_ok=True)
    for f in files:
        shutil.copy2(f, dest / f.name)
    print(f"films copiés : {len(files)} fichiers, {dir_size(dest)} octets -> {dest}")
    return [f.name for f in files]


def dir_size(path: Path) -> int:
    return sum(f.stat().st_size for f in path.rglob("*") if f.is_file())


# --- Construction ---------------------------------------------------------------------------------


def build(dist: Path, demo: list[Path] | None, media: Path | None = None) -> None:
    site = load_json(DATA / "site.json")
    targets_raw = (DATA / "targets.json").read_bytes()
    targets = json.loads(targets_raw)
    validate(site, targets)
    if b"0" * 64 in targets_raw:
        warn("targets.json : empreinte SHA-256 provisoire (64 zéros), site à relire seulement, ne pas déployer")
    film_labels, films, film_cues = load_films(site["languages"])
    media_files = check_media(media, films) if media else []

    if dist.exists():
        # Garde-fou : on n'efface qu'un dossier vide ou une construction précédente du site.
        looks_built = (dist / ".htaccess").exists() and (dist / "sitemap.xml").exists()
        if any(dist.iterdir()) and not looks_built:
            raise SystemExit(f"refus d'effacer {dist} : ce n'est pas un dossier de construction du site")
        shutil.rmtree(dist)
    dist.mkdir(parents=True)

    # Fichiers statiques du site ; feuille de style et script sous un nom à empreinte.
    builder = Builder(site, targets, dist)
    builder.assets["css"] = "/assets/css/" + fingerprint(STATIC / "css" / "site.css", dist / "assets" / "css")
    for name in ("theme", "site", "hero", "scenes"):
        builder.assets[name] = "/assets/js/" + fingerprint(STATIC / "js" / f"{name}.js", dist / "assets" / "js")
    # icon-32.png ne sert qu'aux icônes de la racine.
    shutil.copytree(STATIC / "img", dist / "assets" / "img", ignore=shutil.ignore_patterns("icon-32.png"))

    # Identité graphique : tout assets/brand/ du dépôt, copié tel quel (page Identité visuelle,
    # Open Graph, en-tête et pied de page), plus les icônes de la racine.
    shutil.copytree(REPO / "assets" / "brand", dist / "assets" / "brand")
    shutil.copy2(REPO / "assets" / "brand" / "app-icon-dark.svg", dist / "favicon.svg")
    shutil.copy2(STATIC / "img" / "icon-32.png", dist / "favicon-32.png")
    shutil.copy2(STATIC / "img" / "icon-180.png", dist / "apple-touch-icon.png")
    (dist / "favicon.ico").write_bytes(make_ico((STATIC / "img" / "icon-32.png").read_bytes()))

    # Démonstration copiée avant les pages : la page Essayer et le .htaccess dépendent de la
    # présence du récepteur.
    if demo:
        copy_demo(demo, dist)
    builder.receiver = (dist / "demo" / "vorqalux-receiver.js").is_file()
    builder.sender = (dist / "demo" / "vorqalux-sender.js").is_file()

    # Films : .mp4 hors dépôt (--media) vers dist/media/ ; affiches (hors dépôt aussi, même dossier)
    # et sous-titres du dépôt vers dist/assets/film/. Sans --media, les pages n'ont aucune section film.
    builder.film_specs = {f["id"]: f for f in films}
    builder.film_labels = film_labels
    builder.film_cues = film_cues
    film_files: list[str] = []
    if media:
        film_files = copy_media(media_files, dist)
        builder.films = dict(builder.film_specs)
        (dist / "assets" / "film").mkdir(parents=True, exist_ok=True)
        for film in films:
            for files in film["files"].values():
                shutil.copy2(media / files["poster"], dist / "assets" / "film" / files["poster"])
                shutil.copy2(STATIC / "film" / files["captions"], dist / "assets" / "film" / files["captions"])
    elif films:
        warn(f"films : construction sans --media, aucune section film dans les pages "
             f"({len(films)} film(s) déclaré(s) dans data/films.json)")

    # Empreinte des données employées : check.py --livrables refuse un dist/ construit avant la dernière
    # modification de targets.json.
    write(dist / "build.json", json.dumps({"targets_sha256": hashlib.sha256(targets_raw).hexdigest()}) + "\n")

    pages = []
    for page_id in site["pages"]:
        for lang in site["languages"]:
            src = CONTENT / lang / f"{page_id}.html"
            if not src.exists():
                raise SystemExit(f"page manquante : {src}")
            meta, body = read_page(src)
            builder.page_id = page_id
            html_text = builder.render(page_id, lang, meta, builder.expand(body, lang))
            rel = builder.url(page_id, lang).strip("/")
            out = dist / rel / "index.html" if rel else dist / "index.html"
            write(out, html_text)
            pages.append(out)

    meta, body = read_page(CONTENT / "404.html")
    builder.page_id = "404"
    write(dist / "404.html", builder.render("404", "en", meta, builder.expand(body, "en"), standalone=True))
    pages.append(dist / "404.html")

    for src, rel in sorted(builder.used_assets, key=lambda x: x[1]):
        dest = dist / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)

    # Fichiers de preuve de propriété demandés par les moteurs de recherche, copiés tels quels à
    # la racine (static/root/). Les retirer ferait perdre la validation du site.
    root_dir = STATIC / "root"
    if root_dir.is_dir():
        for src in sorted(root_dir.iterdir()):
            if src.is_file():
                shutil.copy2(src, dist / src.name)

    domain = site["domain"].rstrip("/")
    write(dist / "robots.txt", f"User-agent: *\nAllow: /\n\nSitemap: {domain}/sitemap.xml\n")
    write(dist / "sitemap.xml", sitemap(builder))
    camera = ([builder.url("try", lang) for lang in site["languages"]] if builder.receiver else None)
    write(dist / ".htaccess", htaccess(domain, camera, film_files))
    write(dist / "site.webmanifest", webmanifest(site))

    # Fichier de démonstration de la page Essayer (facultatif).
    if (STATIC / "demo-media").is_dir():
        shutil.copytree(STATIC / "demo-media", dist / "demo-media")

    # Vidéo de démonstration (facultative) et fichier de vérification de la Search Console.
    video_dir = STATIC / "video"
    if (site.get("video") or {}).get("file") and video_dir.is_dir():
        shutil.copytree(video_dir, dist / "assets" / "video")
        size = dir_size(dist / "assets" / "video")
        if size > 8 * 1048576:
            raise SystemExit(f"vidéo : {size} octets, au-delà du budget de 8 Mo")
    sc = site.get("search_console") or {}
    if sc.get("file_name"):
        if not re.fullmatch(r"google[0-9a-f]+\.html", sc["file_name"]):
            raise SystemExit("search_console.file_name : nom attendu de la forme google<hexadécimal>.html")
        write(dist / sc["file_name"], f"google-site-verification: {sc['file_name']}\n")

    total = dir_size(dist)
    print(f"{len(pages)} pages écrites dans {dist}")
    print(f"poids total : {total} octets ({total / 1048576:.2f} Mio)")
    if film_files:
        unused = sorted(f["id"] for f in films if not any(f in v for v in builder.films_on_page.values()))
        if unused:
            warn(f"films copiés mais placés dans aucune page : {', '.join(unused)}")
        print(f"dont films (/media/) : {dir_size(dist / 'media')} octets")
    if warnings:
        print(f"{len(warnings)} avertissement(s), voir ci-dessus.")


class Handler(http.server.SimpleHTTPRequestHandler):
    def send_error(self, code, message=None, explain=None):
        page = Path(self.directory) / "404.html"
        if code == 404 and page.exists():
            body = page.read_bytes()
            self.send_response(404)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)
            return
        super().send_error(code, message, explain)


Handler.extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                          ".wasm": "application/wasm", ".js": "text/javascript", ".mjs": "text/javascript",
                          ".svg": "image/svg+xml", ".webp": "image/webp",
                          ".webmanifest": "application/manifest+json", ".mp4": "video/mp4", ".vtt": "text/vtt"}


def serve(dist: Path, port: int) -> None:
    handler = functools.partial(Handler, directory=str(dist))
    with http.server.ThreadingHTTPServer(("127.0.0.1", port), handler) as httpd:
        print(f"site servi sur http://127.0.0.1:{port}/ (Ctrl+C pour arrêter)")
        try:
            httpd.serve_forever()
        except KeyboardInterrupt:
            pass


def main() -> None:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Construit le site statique de vorqalux.com.")
    parser.add_argument("--dist", type=Path, default=SITE / "dist", help="dossier de sortie (site/dist par défaut)")
    parser.add_argument("--demo", type=Path, action="append",
                        help="dossier de distribution de la démonstration (émetteur, récepteur), copié vers "
                             "dist/demo/ ; peut être donné deux fois")
    parser.add_argument("--media", type=Path,
                        help="dossier des films (.mp4 déclarés dans data/films.json, hors dépôt), copiés "
                             "vers dist/media/ ; sans cette option, aucune section film")
    parser.add_argument("--serve", action="store_true", help="sert le site construit en local")
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()
    build(args.dist, args.demo, args.media)
    if args.serve:
        serve(args.dist, args.port)


if __name__ == "__main__":
    main()
