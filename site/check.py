#!/usr/bin/env python3
"""Contrôle du site construit (site/dist/) et de ses sources. Bibliothèque standard seulement.

    python site/check.py [--dist CHEMIN] [--max-mib 20] [--livrables DOSSIER]...

Contrôles (une erreur fait sortir avec le code 1) :
- liens internes : chaque href, src et srcset interne, et chaque url() des CSS, mène à un fichier
  de dist/ ; les ancres (#…) visées existent dans la page cible ;
- aucune ressource externe chargée : seuls les liens <a> et les <link rel="canonical|alternate">
  peuvent viser un autre hôte ; aucune URL http(s) dans les CSS et les scripts du site ;
- conformité à la politique de sécurité du contenu : aucun script en ligne, aucun élément <style>,
  aucun attribut style, aucun gestionnaire d'événement en ligne ; politique sans 'unsafe-inline',
  identique dans chaque page et dans l'en-tête du .htaccess ;
- .htaccess : type application/wasm, redirections https et www, page 404, Options -Indexes,
  en-têtes de sécurité, cache, compression ;
- noms de fichiers en ASCII minuscule sans espace, aucun lien symbolique ;
- aucun tiret cadratin (U+2014), aucune mention interdite, aucun lien réservé aux testeurs ;
- poids hors films (/media/) sous le plafond (20 Mio par défaut ; budget visé : moins de 5 Mio hors
  vidéo et hors démonstration), poids total de dist/ films compris sous la limite de l'hébergement
  (100 Mo : erreur au-delà de 95 Mo, avertissement au-delà de 80 Mo, 1 Mo = 10^6 octets),
  feuilles de style sous 120 Ko et scripts du site sous 150 Ko (non compressés) ;
- empreintes provisoires : 64 zéros à la place d'un SHA-256, dans data/targets.json ou dans une page
  de dist/, sont une erreur (le fichier publié n'est pas encore connu : ne pas déployer) ;
- dist/ construit à partir du targets.json courant (empreinte dans dist/build.json) : avertissement,
  ou erreur avec --livrables ;
- avec --livrables DOSSIER (à répéter s'il y en a plusieurs), exigé avant tout déploiement : SHA-256
  recalculé pour chaque fichier de targets.json présent dans ce dossier et comparé à celui du site ;
  erreur s'il diffère, ou si un fichier publié pour Linux ou macOS (LIVRABLES_EXIGES) y manque ;
- films (data/films.json) : sous-titres de chaque film déclaré présents dans
  site/static/film/ (affiches et .mp4 hors dépôt) ; si dist/ a ses films (build.py --media), dist/media/ ne contient que des
  films déclarés, chaque .mp4 déclaré y est avec un lecteur sur une page et un VideoObject qui le
  vise, un VideoObject par lecteur de film (source sous /media/), et les adresses des données structurées VideoObject, des balises og:video et de l'extension vidéo du
  plan du site mènent à des fichiers de dist/ ; .htaccess avec les types video/mp4 et text/vtt et
  un cache d'un an pour chaque film ; sans films, un avertissement ;
- référencement : titre et description uniques et de longueur raisonnable par page, un seul h1,
  canonical vers la page elle-même, hreflang réciproques, données structurées JSON-LD valides
  (blocs application/ld+json, seuls scripts en ligne admis : ce sont des données, pas du code),
  sitemap.xml cohérent avec les pages, chaque page liée depuis au moins deux autres, liens
  sortants en rel="noopener" ;
- style des textes publiés : mots et tournures bannis par les règles d'écriture du projet ;
- chaque page existe dans les deux langues, avec le bon attribut lang, un titre, une description,
  un seul h1, des liens hreflang réciproques, et un texte alternatif pour chaque image.

Le dossier dist/demo/ (paquet construit depuis web/sender) n'est contrôlé que pour le tiret
cadratin, les mentions interdites et les URL externes (en avertissement pour ses scripts). Son
absence est permise et signalée en avertissement : la page de démonstration ne lie alors aucun
script de /demo/ et affiche son repli. Le récepteur (/demo/vorqalux-receiver.js) n'est lié que s'il
est copié ; la caméra n'est alors permise, par le .htaccess, que sur la page Essayer.
"""

from __future__ import annotations

import argparse
import html
import json
import hashlib
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urljoin, urlsplit

SITE = Path(__file__).resolve().parent
EM_DASH = "\u2014"  # tiret cadratin, écrit en échappement
PROVISIONAL_SHA256 = "0" * 64  # empreinte d'un fichier pas encore fabriqué (data/targets.json)
# Cibles dont chaque fichier publié doit être dans le dossier donné à --livrables. Un canal sans url
# n'est pas publié : son fichier n'est pas attendu.
LIVRABLES_EXIGES = ("linux", "macos")
# Mentions interdites par les règles du projet. Les mots eux-mêmes ne figurent pas dans ce fichier :
# seules leurs empreintes (SHA-256, 16 premiers chiffres) y sont, comparées à celles des mots du texte
# (en minuscules), des paires de mots voisins, et de quelques sigles en majuscules.
FORBIDDEN_WORDS = {'382b92d661a497f9', 'de2187af3fb01170', 'd6f3f7e7c9ea21a7', '7d3194f79e645c42', 'eea82f53ecaed277', 'c70eca6b0f88f44d', 'c857d09db23e6822', '487b91042c7cf27a', '5d72436256ada538', '60965168ce762e94', 'a39a7ffad4a3013f', '3ea125d0bff386e6', '7813670ff886c2f9'}
FORBIDDEN_PAIRS = {'dd882975dc879b30', '803b3eb2b6af0271', 'fb92df03882eb4f7'}
FORBIDDEN_EXACT = {'a75d067fa44bca81', '11fb682be0a0233d'}
FORBIDDEN = [
    (re.compile(r"internaltes[t]|apps/testin[g]", re.I), "lien réservé aux testeurs de Google Play"),
    (re.compile(r"comin[g] soon|bientôt disponibl[e]|bientôt su[r]", re.I), "annonce de disponibilité"),
]
WORD_RX = re.compile(r"[A-Za-zÀ-ÖØ-öø-ÿŒœ0-9]+(?:-[A-Za-zÀ-ÖØ-öø-ÿŒœ0-9]+)*")


def _h(token: str) -> str:
    return hashlib.sha256(token.encode("utf-8")).hexdigest()[:16]


def forbidden_mentions(text: str):
    """Rend (position, mot) de la première mention interdite, ou None."""
    prev = None
    for m in WORD_RX.finditer(text):
        tok = m.group(0)
        low = tok.lower()
        if _h(low) in FORBIDDEN_WORDS or _h(tok) in FORBIDDEN_EXACT:
            return m.start(), tok
        if prev is not None and _h(prev[1] + " " + low) in FORBIDDEN_PAIRS:
            return prev[0], text[prev[0]:m.end()]
        prev = (m.start(), low)
    return None
TEXT_EXT = {".html", ".css", ".js", ".mjs", ".svg", ".xml", ".txt", ".json", ".md", ".py", ".htaccess", ".vtt"}
# Hébergement mutualisé limité à 100 Mo (1 Mo = 10^6 octets, lecture la plus stricte).
HOSTING_ERROR = 95_000_000
HOSTING_WARN = 80_000_000
VIDEO_FIELDS = ("name", "description", "thumbnailUrl", "uploadDate", "duration", "contentUrl", "inLanguage", "transcript")
LOADING_ATTRS = {"src", "srcset", "poster", "data", "background"}


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.lang = None
        self.refs: list[tuple[str, str, str]] = []  # (balise, attribut, valeur)
        self.ids: set[str] = set()
        self.dup_ids: set[str] = set()
        self.h1 = 0
        self.title = ""
        self._in_title = False
        self.description = None
        self.alternates: dict[str, str] = {}
        self.imgs_without_alt = 0
        self.inline_scripts = 0
        self.jsonld: list[str] = []
        self.canonical = None
        self.external_without_noopener: list[str] = []
        self.text_parts: list[str] = []
        self.headings: list[str] = []
        self._in_body = False
        self._in_heading = False
        self._in_jsonld = False
        self._skip_text = 0
        self.inline_styles = 0
        self.style_elements = 0
        self.csp = None
        self.inline_handlers = 0
        self._in_script = False
        self._script_has_src = False
        # Lecteurs des films (source sous /media/) ; les autres <video> (macro {{video}}) n'en sont pas.
        self.film_sources: list[str] = []
        self._video_src = None
        self.og_video = None

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "html":
            self.lang = a.get("lang")
        if tag == "video":
            self._video_src = [a.get("src")] if a.get("src") else []
        if tag == "source" and self._video_src is not None and a.get("src"):
            self._video_src.append(a["src"])
        if tag == "meta" and a.get("property") == "og:video":
            self.og_video = a.get("content")
        if "id" in a:
            (self.dup_ids if a["id"] in self.ids else self.ids).add(a["id"])
        if tag == "h1":
            self.h1 += 1
        if tag in ("h1", "h2", "h3"):
            self._in_heading = True
            self.headings.append("")
        if tag == "body":
            self._in_body = True
        if tag == "title" and not self._in_body:
            self._in_title = True
        if tag == "meta" and a.get("name") == "description":
            self.description = a.get("content")
        if tag == "img" and "alt" not in a:
            self.imgs_without_alt += 1
        if tag == "script":
            self._in_script = True
            self._script_has_src = "src" in a
            self._in_jsonld = a.get("type") == "application/ld+json"
            if self._in_jsonld:
                self.jsonld.append("")
        if tag in ("script", "style", "code", "pre"):
            self._skip_text += 1
        if tag == "link" and a.get("rel") == "canonical":
            self.canonical = a.get("href")
        if tag == "a" and (a.get("href") or "").startswith("http"):
            if "noopener" not in (a.get("rel") or ""):
                self.external_without_noopener.append(a.get("href"))
        if "style" in a:
            self.inline_styles += 1
        if tag == "style":
            self.style_elements += 1
        if tag == "meta" and (a.get("http-equiv") or "").lower() == "content-security-policy":
            self.csp = a.get("content")
        if any(k.startswith("on") for k in a):
            self.inline_handlers += 1
        if tag == "link" and a.get("rel") == "alternate" and a.get("hreflang"):
            self.alternates[a["hreflang"]] = a.get("href", "")
        for key, value in a.items():
            if value is None:
                continue
            if key in ("href", "src", "srcset", "poster", "data", "action", "formaction"):
                self.refs.append((tag, key, value))
            if tag == "meta" and a.get("http-equiv", "").lower() == "refresh" and key == "content":
                self.refs.append((tag, "refresh", value.split("url=", 1)[-1]))

    def handle_endtag(self, tag):
        if tag == "video" and self._video_src is not None:
            film = [s for s in self._video_src if s.startswith("/media/")]
            if film:
                self.film_sources.append(film[0])
            self._video_src = None
        if tag in ("h1", "h2", "h3"):
            self._in_heading = False
        if tag == "title":
            self._in_title = False
        if tag == "script":
            self._in_script = False
            self._in_jsonld = False
        if tag in ("script", "style", "code", "pre") and self._skip_text:
            self._skip_text -= 1

    def handle_data(self, data):
        if self._in_title:
            self.title += data
        if self._in_jsonld:
            self.jsonld[-1] += data
        elif self._in_script and not self._script_has_src and data.strip():
            self.inline_scripts += 1
        if not self._skip_text:
            self.text_parts.append(data)
        if self._in_heading:
            self.headings[-1] += data


def published_files(tdata: dict):
    """Rend (nom du fichier, empreinte, exigé, emplacement) pour chaque fichier publié par targets.json."""
    for t in tdata["targets"]:
        for i, ch in enumerate(t.get("channels", [])):
            if ch.get("url") and "sha256" in ch:
                yield ch["url"].rsplit("/", 1)[-1], ch["sha256"], t["id"] in LIVRABLES_EXIGES, f"{t['id']}, canal {i}"
    for s in tdata["sdk"]:
        pkg = s.get("package") or {}
        if pkg.get("url") and "sha256" in pkg:
            yield pkg["url"].rsplit("/", 1)[-1], pkg["sha256"], False, f"SDK {s['id']}"


def check_deliverables(folders: list[Path], tdata: dict, err) -> None:
    """Compare chaque fichier publié, s'il est dans l'un des dossiers, à l'empreinte qu'affiche le site."""
    for folder in folders:
        if not folder.is_dir():
            err(f"--livrables : dossier introuvable ({folder})")
    for name, expected, required, where in published_files(tdata):
        found = [folder / name for folder in folders if (folder / name).is_file()]
        if not found and required:
            err(f"--livrables : {name} manque ({where})")
        for f in found:
            got = hashlib.sha256(f.read_bytes()).hexdigest()
            if got == expected:
                print(f"livrable conforme : {name} {got}")
            else:
                err(f"--livrables : {f} a l'empreinte {got}, targets.json dit {expected} ({where})")


def page_url(dist: Path, f: Path) -> str:
    rel = f.relative_to(dist).as_posix()
    if rel.endswith("index.html"):
        rel = rel[: -len("index.html")]
    return "/" + rel


def resolve(dist: Path, path: str) -> Path | None:
    target = dist / path.lstrip("/")
    if path.endswith("/") or target.is_dir():
        target = target / "index.html"
    return target if target.is_file() else None


def main() -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser()
    parser.add_argument("--dist", type=Path, default=SITE / "dist")
    parser.add_argument("--max-mib", type=float, default=20.0)
    parser.add_argument("--livrables", type=Path, action="append", default=[], metavar="DOSSIER",
                        help="dossier des fichiers publiés, exigé avant un déploiement (option répétable)")
    args = parser.parse_args()
    dist: Path = args.dist
    if not (dist / "index.html").exists():
        print(f"ERREUR : {dist} ne contient pas de site construit (lancer site/build.py)")
        return 1

    site = json.loads((SITE / "data" / "site.json").read_text(encoding="utf-8"))
    domain_host = urlsplit(site["domain"]).netloc
    errors: list[str] = []
    warns: list[str] = []
    demo_dir = dist / "demo"
    if not (demo_dir / "vorqalux-sender.js").exists():
        warns.append("paquet de l'émetteur absent de /demo/ (build.py --demo) : la page Essayer affiche son repli")

    def err(msg):
        errors.append(msg)

    # 1. Pages HTML : liens, ressources, CSP, accessibilité de base.
    pages: dict[str, Page] = {}
    # Les fichiers de preuve de propriété (static/root/) ne sont pas des pages du site.
    proofs = {f.name for f in (SITE / "static" / "root").glob("*")} if (SITE / "static" / "root").is_dir() else set()
    html_files = sorted(p for p in dist.rglob("*.html") if demo_dir not in p.parents
                        and not (p.parent == dist and p.name in proofs))
    for f in html_files:
        p = Page()
        p.feed(f.read_text(encoding="utf-8"))
        pages[page_url(dist, f)] = p
    links_checked = 0
    for f in html_files:
        url = page_url(dist, f)
        p = pages[url]
        where = f.relative_to(dist).as_posix()
        if p.inline_scripts:
            err(f"{where} : {p.inline_scripts} script(s) en ligne (interdit par la CSP)")
        if p.inline_styles:
            err(f"{where} : {p.inline_styles} attribut(s) style (interdit par la CSP)")
        if p.style_elements:
            err(f"{where} : {p.style_elements} élément(s) <style> en ligne (interdit par la CSP)")
        if not p.csp:
            err(f"{where} : politique de sécurité du contenu absente")
        elif "unsafe-inline" in p.csp or "unsafe-eval'" in p.csp.replace("wasm-unsafe-eval'", ""):
            err(f"{where} : politique de sécurité trop large ({p.csp})")
        if p.inline_handlers:
            err(f"{where} : gestionnaire d'événement en ligne")
        if p.imgs_without_alt:
            err(f"{where} : image sans attribut alt")
        if p.dup_ids:
            err(f"{where} : identifiants en double {sorted(p.dup_ids)}")
        if p.h1 != 1:
            err(f"{where} : {p.h1} titres h1 (un seul attendu)")
        if not p.title.strip() or not p.description:
            err(f"{where} : titre ou description manquant")
        for tag, attr, value in p.refs:
            values = [v.strip().split(" ")[0] for v in value.split(",")] if attr == "srcset" else [value]
            for v in values:
                if not v or v.startswith(("mailto:", "tel:", "data:")):
                    continue
                parts = urlsplit(urljoin(url, v))
                external = bool(parts.netloc)
                if external:
                    if tag == "a" and attr == "href":
                        continue
                    if tag == "link" and attr == "href" and parts.netloc == domain_host:
                        continue  # canonical et hreflang : pas un chargement
                    err(f"{where} : ressource externe chargée par <{tag} {attr}> : {v}")
                    continue
                links_checked += 1
                target = resolve(dist, parts.path)
                if target is None:
                    if parts.path.startswith("/demo/") and not demo_dir.exists():
                        warns.append(f"{where} : {parts.path} absent (dossier de démonstration non copié, repli affiché)")
                    else:
                        err(f"{where} : lien interne cassé <{tag} {attr}> : {v}")
                    continue
                if parts.fragment and target.suffix == ".html":
                    tp = pages.get(page_url(dist, target))
                    if tp is not None and parts.fragment not in tp.ids:
                        err(f"{where} : ancre absente #{parts.fragment} dans {page_url(dist, target)}")

    # 2. Deux langues pour chaque page, hreflang réciproques.
    domain = site["domain"].rstrip("/")
    for page_id, by_lang in site["pages"].items():
        for lang, path in by_lang.items():
            target = resolve(dist, path)
            if target is None:
                err(f"page {page_id} : version {lang} absente ({path})")
                continue
            p = pages[page_url(dist, target)]
            if p.lang != lang:
                err(f"{path} : lang={p.lang!r}, attendu {lang!r}")
            for other, other_path in by_lang.items():
                if p.alternates.get(other) != domain + other_path:
                    err(f"{path} : hreflang {other} manquant ou faux")
            if "x-default" not in p.alternates:
                err(f"{path} : hreflang x-default manquant")
    for f in html_files:
        url = page_url(dist, f)
        if url not in {p for v in site["pages"].values() for p in v.values()} and url != "/404.html":
            err(f"page orpheline, absente de site.json : {url}")

    # 3. CSS et scripts du site : aucune URL externe, url() résolues.
    for f in list(dist.rglob("*.css")) + list(dist.rglob("*.js")) + list(dist.rglob("*.mjs")):
        in_demo = demo_dir in f.parents
        text = f.read_text(encoding="utf-8", errors="replace")
        # Les images en data: (grain SVG) ne chargent rien : leur espace de noms n'est pas une requête.
        text = re.sub(r'url\("data:[^"]*"\)', "", text)
        where = f.relative_to(dist).as_posix()
        for m in re.finditer(r"https?://[^\s'\")]+", text):
            msg = f"{where} : URL externe {m.group(0)}"
            (warns if in_demo else errors).append(msg)
        if f.suffix == ".css" and not in_demo:
            if "@import" in text:
                err(f"{where} : @import interdit")
            for m in re.finditer(r"url\(\s*['\"]?([^'\")]+)", text):
                v = m.group(1)
                if v.startswith("data:"):
                    continue
                if resolve(dist, urlsplit(urljoin(page_url(dist, f), v)).path) is None:
                    err(f"{where} : url() cassée {v}")

    # 4. SVG servis : aucune référence externe (les espaces de noms xmlns ne chargent rien).
    for f in dist.rglob("*.svg"):
        text = f.read_text(encoding="utf-8", errors="replace")
        text = re.sub(r'xmlns(:\w+)?="[^"]*"', "", text)
        if re.search(r'(href|src)\s*=\s*"https?://', text) or "<script" in text:
            err(f"{f.relative_to(dist).as_posix()} : référence externe ou script dans un SVG")

    # 5. Tiret cadratin et mentions interdites, dans dist/ et dans les sources du site.
    scanned = 0
    roots = [(dist, True), (SITE, False)]
    for root, is_dist in roots:
        for f in root.rglob("*"):
            if not f.is_file():
                continue
            if not is_dist and (dist in f.parents or f.parent.name == "__pycache__"):
                continue
            if f.suffix not in TEXT_EXT and f.name not in (".htaccess",):
                continue
            text = f.read_text(encoding="utf-8", errors="replace")
            scanned += 1
            where = f.as_posix()
            if EM_DASH in text:
                err(f"{where} : tiret cadratin (U+2014), ligne {text[:text.index(EM_DASH)].count(chr(10)) + 1}")
            for rx, label in FORBIDDEN:
                m = rx.search(text)
                if m:
                    line = text[: m.start()].count("\n") + 1
                    err(f"{where} : mention interdite ({label}) « {m.group(0)} », ligne {line}")
            found = forbidden_mentions(text)
            if found:
                line = text[: found[0]].count("\n") + 1
                err(f"{where} : mention interdite par les règles du projet « {found[1]} », ligne {line}")

    # 6. .htaccess (Apache) et cohérence de la politique de sécurité.
    ht = dist / ".htaccess"
    if not ht.exists():
        err(".htaccess absent")
    else:
        text = ht.read_text(encoding="utf-8")
        host = urlsplit(site["domain"]).netloc
        needed = {
            "type wasm": r"AddType application/wasm \.wasm",
            "page 404": r"ErrorDocument 404 /404\.html",
            "Options -Indexes": r"Options -Indexes",
            "redirection https": r"RewriteCond %\{HTTPS\} !=on",
            "redirection www": r"RewriteCond %\{HTTP_HOST\} \^www",
            "cible des redirections": re.escape(f"RewriteRule ^ https://{host}%{{REQUEST_URI}} [L,R=301]"),
            "nosniff": r'X-Content-Type-Options "nosniff"',
            "no-referrer": r'Referrer-Policy "no-referrer"',
            "Permissions-Policy": r'Permissions-Policy "camera=\(\), microphone=\(\), geolocation=\(\)"',
            "cache long à empreinte": r"max-age=31536000, immutable",
            # Sans condition : %{HTTPS} ne vaut pas « on » derrière le mandataire TLS de l'hébergeur.
            "HSTS": r'Strict-Transport-Security "max-age=\d+"[ \t]*$',
            "HTML no-cache": r'FilesMatch "\\\.html\$"[\s\S]*?no-cache',
            "compression": r"<IfModule mod_deflate\.c>",
            "en-têtes sous IfModule": r"<IfModule mod_headers\.c>",
        }
        for label, rx in needed.items():
            if not re.search(rx, text, re.M):
                err(f".htaccess : directive manquante ({label})")
        # Caméra : refusée partout ; permise au site lui-même sur la page Essayer, et seulement si le
        # récepteur dans le navigateur est installé sous /demo/.
        receiver = (dist / "demo" / "vorqalux-receiver.js").is_file()
        cam = re.findall(r'<If "%\{REQUEST_URI\} =~ m#\^/\(([^)]*)\)/#">\s*Header always set Permissions-Policy '
                         r'"camera=\(self\), microphone=\(\), geolocation=\(\)"\s*</If>', text)
        if text.count("camera=(self)") != len(cam):
            err(".htaccess : caméra permise hors du bloc prévu pour la page Essayer")
        if receiver:
            expected = {site["pages"]["try"][lang].strip("/") for lang in site["languages"]}
            if len(cam) != 1 or set(cam[0].split("|")) != expected:
                err(f".htaccess : récepteur installé, la caméra doit être permise sur {sorted(expected)} seulement")
        elif cam:
            err(".htaccess : caméra permise alors que le récepteur n'est pas installé")
        m = re.search(r'Content-Security-Policy "([^"]+)"', text)
        if not m:
            err(".htaccess : en-tête Content-Security-Policy absent")
        else:
            header = m.group(1)
            if "unsafe-inline" in header or "'wasm-unsafe-eval'" not in header:
                err(f".htaccess : politique de sécurité inattendue ({header})")
            metas = {p.csp for p in pages.values() if p.csp}
            for meta in metas:
                if header != meta + "; frame-ancestors 'none'":
                    err(".htaccess : la politique de l'en-tête diffère de celle des pages")

    # 7. Noms de fichiers et liens symboliques (dépôt par SFTP).
    for f in dist.rglob("*"):
        rel = f.relative_to(dist).as_posix()
        if f.is_symlink():
            err(f"lien symbolique interdit : {rel}")
        for part in rel.split("/"):
            if not re.fullmatch(r"[a-z0-9._-]+", part):
                err(f"nom de fichier hors ASCII minuscule sans espace : {rel}")
                break

    # 8. Poids total : le plafond du site porte sur tout sauf les films déclarés (/media/), que la
    # limite de l'hébergement encadre avec le reste. Films lus dans les sources (data/films.json) :
    # contrôler un dist/ construit depuis une autre révision le compare aux données courantes.
    films_cfg = json.loads((SITE / "data" / "films.json").read_text(encoding="utf-8"))
    films = films_cfg.get("films") or []
    declared_mp4 = {files.get("video"): (film.get("id"), lang)
                    for film in films for lang, files in (film.get("files") or {}).items()}
    media_dir = dist / "media"
    total = sum(f.stat().st_size for f in dist.rglob("*") if f.is_file())
    media_size = sum(f.stat().st_size for f in media_dir.glob("*.mp4") if f.name in declared_mp4)
    if total - media_size > args.max_mib * 1048576:
        err(f"poids hors films {(total - media_size) / 1048576:.2f} Mio au-delà de {args.max_mib} Mio")
    if total > HOSTING_ERROR:
        err(f"poids total {total / 1e6:.1f} Mo au-delà de {HOSTING_ERROR / 1e6:.0f} Mo (hébergement limité à 100 Mo)")
    elif total > HOSTING_WARN:
        warns.append(f"poids total {total / 1e6:.1f} Mo au-delà de {HOSTING_WARN / 1e6:.0f} Mo (hébergement limité à 100 Mo)")

    css_size = sum(f.stat().st_size for f in dist.rglob("*.css") if demo_dir not in f.parents)
    js_size = sum(f.stat().st_size for f in dist.rglob("*.js") if demo_dir not in f.parents)
    if css_size > 120 * 1024:
        err(f"feuilles de style : {css_size} octets, au-delà de 120 Ko")
    if js_size > 150 * 1024:
        err(f"scripts du site : {js_size} octets, au-delà de 150 Ko")
    # Le budget visé de 5 Mio porte sur le site lui-même : composants de démonstration (/demo/),
    # fichier de démonstration (/demo-media/), vidéo et films (/media/, affiches et sous-titres de
    # /assets/film/) comptent seulement dans le plafond.
    extra_dirs = [demo_dir, dist / "demo-media", dist / "assets" / "video", dist / "media", dist / "assets" / "film"]
    extra = sum(f.stat().st_size for d in extra_dirs if d.exists() for f in d.rglob("*") if f.is_file())
    own = total - extra
    print(f"poids : site {own / 1048576:.2f} Mio, démonstration et vidéo {extra / 1048576:.2f} Mio "
          f"(dont films {media_size / 1048576:.2f} Mio), total {total / 1048576:.2f} Mio ({total / 1e6:.1f} Mo)")
    if own > 5 * 1048576:
        warns.append(f"poids du site {own / 1048576:.2f} Mio, au-delà du budget visé de 5 Mio")

    # 8 bis. Chemins du dépôt : tout passe par la table repo_paths de site.json (« @clé »), pour que
    # le rangement du dépôt ne demande de changer qu'une table.
    root_ok = {"issues", "releases", "security", "LICENSE", "NOTICE", "SECURITY.md", "README.md", "README.fr.md"}
    for src in sorted((SITE / "content").rglob("*.html")):
        for m in re.finditer(r"\{\{repo(?:-path)?:([^}|]+)", src.read_text(encoding="utf-8")):
            arg = m.group(1).strip("/")
            if not arg.startswith("@") and arg not in root_ok and not arg.startswith(("issues/", "releases/")):
                err(f"{src.relative_to(SITE).as_posix()} : chemin du dépôt en dur ({arg}), passer par @clé de repo_paths")
    tdata = json.loads((SITE / "data" / "targets.json").read_text(encoding="utf-8"))
    for t in tdata["targets"]:
        sp = t.get("source_path")
        if sp and not sp.startswith("@") and sp not in root_ok:
            err(f"targets.json : source_path en dur ({sp})")
    for sdk in tdata["sdk"]:
        for pth in sdk.get("paths", []) + [ex["source"] for ex in sdk.get("examples", [])]:
            if not pth.startswith("@"):
                err(f"targets.json : chemin du dépôt en dur ({pth})")

    # 8 bis A. Empreintes provisoires : 64 zéros dans targets.json tant que le fichier à publier n'est
    # pas fabriqué. Refusées dans les données et dans les pages construites : rien ne se déploie avant.
    def provisional(node, path):
        if isinstance(node, dict):
            for k, v in node.items():
                yield from provisional(v, f"{path}.{k}" if path else k)
        elif isinstance(node, list):
            for i, v in enumerate(node):
                name = v.get("id") if isinstance(v, dict) else None
                yield from provisional(v, f"{path}[{name or i}]")
        elif isinstance(node, str) and node == PROVISIONAL_SHA256:
            yield path

    # 8 bis B. Livrables et fraîcheur de dist/ : les pages doivent venir des données que l'on contrôle.
    stamp = dist / "build.json"
    built_from = json.loads(stamp.read_text(encoding="utf-8")).get("targets_sha256") if stamp.is_file() else None
    if built_from != hashlib.sha256((SITE / "data" / "targets.json").read_bytes()).hexdigest():
        msg = "dist/ n'a pas été construit à partir du targets.json courant : relancer site/build.py"
        (err if args.livrables else warns.append)(msg)
    if args.livrables:
        check_deliverables(args.livrables, tdata, err)

    for path in provisional(tdata, ""):
        err(f"targets.json : empreinte SHA-256 provisoire, à remplacer par celle du fichier publié ({path})")
    for f in html_files:
        if PROVISIONAL_SHA256 in f.read_text(encoding="utf-8"):
            err(f"{f.relative_to(dist).as_posix()} : empreinte SHA-256 provisoire affichée, ne pas déployer")

    # 8 ter. Extraits d'intégration de l'émetteur Web (data-check="web-sender") : contrôlés contre le
    # README du composant (attributs réels, fichiers du paquet, ligne de style, besoins du serveur).
    site_cfg = json.loads((SITE / "data" / "site.json").read_text(encoding="utf-8"))
    wpath = (site_cfg.get("repo_paths") or {}).get("web-sender", "web/sender")
    wreadme = SITE.parent / wpath / "README.md"
    if not wreadme.exists():
        err(f"README du composant introuvable : {wpath}/README.md")
    else:
        wtext = wreadme.read_text(encoding="utf-8")
        attr_section = wtext.split("### Attributs", 1)[-1].split("###", 1)[0]
        real_attrs = set(re.findall(r"^\| `([a-z-]+)` \|", attr_section, re.M))
        for url, pg in pages.items():
            raw = pg.raw if hasattr(pg, "raw") else (dist / url.lstrip("/") / "index.html").read_text(encoding="utf-8") \
                if (dist / url.lstrip("/") / "index.html").exists() else ""
            for block in re.findall(r'<pre[^>]*data-check="web-sender"[^>]*><code[^>]*>(.*?)</code></pre>', raw, re.S):
                code = html.unescape(re.sub(r"<[^>]+>", "", block))
                for tag in re.findall(r"<vorqalux-sender([^>]*)>", code):
                    for name in re.findall(r"([a-z-]+)(?:=\"[^\"]*\")?", tag):
                        if name not in real_attrs:
                            err(f"{url} : attribut {name} absent du README du composant")
                    for val in re.findall(r'lang="([^"]+)"', tag):
                        if val not in ("fr", "en", "auto"):
                            err(f"{url} : valeur lang={val} inconnue du composant")
                for fname in re.findall(r"/(vorqalux-sender\.[a-z]+)\b", code):
                    if f"`{fname}`" not in wtext:
                        err(f"{url} : fichier {fname} absent du paquet décrit par le README")
                for line in code.splitlines():
                    line = line.strip()
                    if line.startswith("vorqalux-sender {") and line not in wtext:
                        err(f"{url} : style « {line} » absent du README du composant")
                for token in re.findall(r"application/wasm|'wasm-unsafe-eval'|worker-src|connect-src|script-src", code):
                    if token not in wtext:
                        err(f"{url} : « {token} » absent du README du composant")

    # 8 quater. Avertissement de photosensibilité : celui du composant, juste avant le départ, suffit
    # sur le parcours d'envoi ; le site le garde à un seul endroit de référence, la FAQ, et jamais
    # plus d'une fois par page.
    epi = re.compile(r"photosensitive epilepsy|épilepsie photosensible", re.I)
    for url, p in pages.items():
        n = len(epi.findall(" ".join(p.text_parts).replace("\u00a0", " ")))
        if n > 1:
            err(f"{url} : avertissement de photosensibilité répété ({n} fois)")
    for ref in (site_cfg["pages"]["faq"][lang] for lang in site_cfg["languages"]):
        pg = pages.get(ref)
        if pg is None or not epi.search(" ".join(pg.text_parts).replace("\u00a0", " ")):
            err(f"{ref} : l'avertissement de photosensibilité de référence manque")

    # 8 quinquies. Aucun calque décoratif fixe au-dessus de la trame : une page qui porte l'émetteur
    # porte la classe has-sender, et la feuille de style y supprime le grain (body::before, fixe,
    # z-index 100). L'essai sans tête compare en plus les pixels de la trame à l'écran.
    css_all = "".join(f.read_text(encoding="utf-8") for f in dist.rglob("*.css") if demo_dir not in f.parents)
    if "body.has-sender::before { content: none; display: none; }" not in css_all:
        err("feuille de style : le grain n'est pas supprimé sur les pages de l'émetteur (body.has-sender::before)")
    for f in sorted(dist.rglob("*.html")):
        if demo_dir in f.parents:
            continue
        raw = f.read_text(encoding="utf-8")
        if 'class="sender-zone"' in raw and not re.search(r'<body class="[^"]*\bhas-sender\b', raw):
            err(f"{f.relative_to(dist).as_posix()} : zone d'émission sans la classe has-sender sur <body>")

    # 9. Éditeur et hébergeur (mentions légales).
    owner = site.get("owner", {})
    if not owner.get("publisher") or not (owner.get("host") or {}).get("name"):
        err("site.json : éditeur ou hébergeur manquant (bloc owner)")

    # 9 bis. Identité (décision du propriétaire du 2026-12-16) : le site crédite l'éditeur de
    # site.json ; l'ancien nom du compte ne reste que dans l'adresse du dépôt GitHub. Une seule adresse
    # électronique publiée, celle du contact de site.json ; toute autre est refusée. La notice du
    # composant de démonstration (/demo/) vient du lot de l'émetteur : signalée, pas refusée.
    allowed_mail = (owner.get("contact_email") or "").lower()
    repo_rx = re.compile(re.escape(urlsplit(site["repo"]).netloc + urlsplit(site["repo"]).path), re.I)
    mail_rx = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
    old_owner = re.compile("free" + "kc", re.I)
    svg_rx = re.compile(r"onde radio|radio waves?|sans radio|no radio(?! link)|radio-free|"
                        r"prototype de recherche|research prototype", re.I)
    for f in dist.rglob("*"):
        if not f.is_file() or (f.suffix not in TEXT_EXT and f.name != ".htaccess"):
            continue
        text = f.read_text(encoding="utf-8", errors="replace")
        rel = f.relative_to(dist).as_posix()
        in_demo = demo_dir in f.parents
        m = old_owner.search(repo_rx.sub("", text))
        if m:
            msg = f"{rel} : ancien nom d'éditeur hors de l'adresse du dépôt"
            (warns.append(msg + " (paquet du composant, à voir avec son lot)") if in_demo else err(msg))
        if f.suffix == ".svg":
            # Texte dessiné dans les SVG : mêmes formules refusées que dans les pages.
            m = svg_rx.search(text)
            if m:
                err(f"{rel} : formule refusée dans le dessin « {m.group(0)} »")
        if not in_demo:
            for addr in set(mail_rx.findall(text)):
                if addr.lower() != allowed_mail:
                    err(f"{rel} : adresse électronique non admise « {addr} »")

    # 10. Référencement.
    domain = site["domain"].rstrip("/")
    titles: dict[str, str] = {}
    descs: dict[str, str] = {}
    for url, p in pages.items():
        where = url
        t = " ".join(p.title.split())
        if not 15 <= len(t) <= 75:
            err(f"{where} : titre de {len(t)} caractères (15 à 75 attendus) : {t}")
        if t in titles:
            err(f"{where} : titre identique à celui de {titles[t]}")
        titles.setdefault(t, url)
        dsc = " ".join((p.description or "").split())
        if url != "/404.html" and not 70 <= len(dsc) <= 160:
            err(f"{where} : description de {len(dsc)} caractères (70 à 160 attendus)")
        if dsc in descs:
            err(f"{where} : description identique à celle de {descs[dsc]}")
        descs.setdefault(dsc, url)
        if url != "/404.html" and p.canonical != domain + url:
            err(f"{where} : canonical {p.canonical!r}, attendu {domain + url}")
        for block in p.jsonld:
            try:
                data = json.loads(block)
            except ValueError as e:
                err(f"{where} : JSON-LD invalide ({e})")
                continue
            if data.get("@context") != "https://schema.org" or not data.get("@graph"):
                err(f"{where} : JSON-LD sans @context schema.org ou sans @graph")
        if url != "/404.html" and not p.jsonld:
            err(f"{where} : aucune donnée structurée JSON-LD")
        for href in p.external_without_noopener:
            err(f"{where} : lien sortant sans rel=\"noopener\" : {href}")

    # Sitemap cohérent avec les pages.
    sm = dist / "sitemap.xml"
    sm_text = sm.read_text(encoding="utf-8") if sm.exists() else ""
    locs = set(re.findall(r"<loc>([^<]+)</loc>", sm_text))
    expected = {domain + path for by_lang in site["pages"].values() for path in by_lang.values()}
    if locs != expected:
        err(f"sitemap.xml : adresses en trop {sorted(locs - expected)}, manquantes {sorted(expected - locs)}")
    if sm_text.count("<lastmod>") != len(locs):
        err("sitemap.xml : lastmod manquant")
    robots = (dist / "robots.txt").read_text(encoding="utf-8") if (dist / "robots.txt").exists() else ""
    if f"Sitemap: {domain}/sitemap.xml" not in robots:
        err("robots.txt : référence au sitemap absente")

    # 10 bis. Films (data/films.json, build.py --media).
    def on_site(u: str, what: str) -> None:
        """Une adresse absolue des métadonnées doit viser le domaine et un fichier de dist/."""
        if not isinstance(u, str) or not u.startswith(domain + "/"):
            err(f"{what} : adresse hors du domaine {u!r}")
        elif resolve(dist, urlsplit(u).path) is None:
            err(f"{what} : {u} ne mène à aucun fichier de dist/")

    for film in films:
        for lang, files in (film.get("files") or {}).items():
            if not files.get("poster"):
                err(f"films.json : film {film.get('id')} ({lang}) sans affiche déclarée")
            for key in ("captions",):
                name = files.get(key)
                src = SITE / "static" / "film" / (name or "")
                if not name or not src.is_file():
                    err(f"films.json : film {film.get('id')} ({lang}) sans {key} dans site/static/film/ ({name})")
                elif key == "captions":
                    vtt = src.read_text(encoding="utf-8-sig")
                    if not re.match(r"WEBVTT(?:[ \t]|$)", vtt.split("\n", 1)[0].rstrip("\r")) or "-->" not in vtt:
                        err(f"site/static/film/{name} : fichier WebVTT sans en-tête ou sans réplique")
    # Données structurées et Open Graph, page par page : un VideoObject par lecteur de film (source
    # sous /media/), qui vise ce même fichier ; les autres <video> (macro {{video}}) ne comptent pas.
    ld_videos: dict[str, int] = {}
    ld_content: set[str] = set()
    players: set[str] = set()
    for url, p in pages.items():
        page_content = []
        for block in p.jsonld:
            try:
                graph = json.loads(block).get("@graph") or []
            except ValueError:
                continue
            for node in graph:
                if node.get("@type") != "VideoObject":
                    continue
                page_content.append(node.get("contentUrl"))
                missing = [k for k in VIDEO_FIELDS if not node.get(k)]
                if missing:
                    err(f"{url} : VideoObject sans {', '.join(missing)}")
                if not re.fullmatch(r"PT(\d+M)?\d+S", str(node.get("duration", ""))):
                    err(f"{url} : VideoObject, durée ISO 8601 attendue ({node.get('duration')!r})")
                if node.get("inLanguage") != p.lang:
                    err(f"{url} : VideoObject en {node.get('inLanguage')!r} sur une page {p.lang!r}")
                for k in ("thumbnailUrl", "contentUrl"):
                    on_site(node.get(k), f"{url} : VideoObject {k}")
        ld_videos[url] = len(page_content)
        ld_content.update(c for c in page_content if isinstance(c, str))
        players.update(p.film_sources)
        if sorted(page_content) != sorted(domain + src for src in p.film_sources):
            err(f"{url} : lecteurs de films {p.film_sources} et VideoObject {page_content} ne se répondent pas")
        if p.film_sources and not p.og_video:
            err(f"{url} : film sans balise og:video")
        if p.og_video:
            on_site(p.og_video, f"{url} : og:video")
    # Fichiers des films : dist/media/ ne contient que des films déclarés, et chaque film déclaré y
    # est, avec son affiche, ses sous-titres, un lecteur sur une page et un VideoObject.
    if films and not media_dir.is_dir():
        warns.append("films de data/films.json absents de dist/ (construction sans --media) : aucune section film")
    if media_dir.is_dir():
        for f in sorted(media_dir.rglob("*")):
            if f.is_file() and (f.parent != media_dir or f.name not in declared_mp4):
                err(f"dist/media/{f.relative_to(media_dir).as_posix()} : fichier qui n'est pas un film de data/films.json")
        ht_text = ht.read_text(encoding="utf-8") if ht.exists() else ""
        for label, rx in (("type video/mp4", r"^AddType video/mp4 \.mp4$"), ("type text/vtt", r"^AddType text/vtt \.vtt$")):
            if not re.search(rx, ht_text, re.M):
                err(f".htaccess : directive manquante ({label})")
        long_cache = [re.compile(p) for p in re.findall(
            r'<FilesMatch "([^"]+)">\s*Header set Cache-Control "public, max-age=31536000, immutable"', ht_text)]
        for f in media_dir.glob("*.mp4"):
            if not any(rx.search(f.name) for rx in long_cache):
                err(f".htaccess : pas de cache long pour /media/{f.name}")
        for film in films:
            for lang, files in film["files"].items():
                where = f"film {film['id']} ({lang})"
                if not (media_dir / files["video"]).is_file():
                    err(f"dist/media/{files['video']} absent ({where})")
                for key in ("poster", "captions"):
                    if not (dist / "assets" / "film" / files[key]).is_file():
                        err(f"dist/assets/film/{files[key]} absent ({where})")
                src = f"/media/{files['video']}"
                if src not in players:
                    err(f"{where} : aucun lecteur de {src} dans les pages")
                if domain + src not in ld_content:
                    err(f"{where} : aucun VideoObject dont contentUrl vise {src}")
    try:
        import xml.etree.ElementTree as ET
        root = ET.fromstring(sm_text)
    except Exception as e:  # noqa: BLE001 : toute erreur d'analyse est un plan du site mal formé
        err(f"sitemap.xml : XML mal formé ({e})")
        root = None
    if root is not None:
        ns = {"s": "http://www.sitemaps.org/schemas/sitemap/0.9", "v": "http://www.google.com/schemas/sitemap-video/1.1"}
        for node in root.findall("s:url", ns):
            loc = node.findtext("s:loc", "", ns)
            vids = node.findall("v:video", ns)
            if len(vids) != ld_videos.get(loc[len(domain):], 0):
                err(f"sitemap.xml : {len(vids)} vidéo(s) pour {loc}, {ld_videos.get(loc[len(domain):], 0)} dans la page")
            for v in vids:
                for tag in ("thumbnail_loc", "title", "description", "content_loc", "duration"):
                    if not (v.findtext(f"v:{tag}", "", ns) or "").strip():
                        err(f"sitemap.xml : {loc}, video:{tag} manquant")
                for tag in ("thumbnail_loc", "content_loc"):
                    on_site(v.findtext(f"v:{tag}", "", ns), f"sitemap.xml : {loc}, video:{tag}")
                d = (v.findtext("v:duration", "", ns) or "").strip()
                if not (d.isdigit() and 1 <= int(d) <= 28800):
                    err(f"sitemap.xml : {loc}, video:duration hors de 1 à 28 800 s")

    # Maillage : chaque page liée depuis au moins deux autres pages.
    inbound: dict[str, set[str]] = {u: set() for u in pages}
    for url, p in pages.items():
        for tag, attr, value in p.refs:
            if tag != "a":
                continue
            parts = urlsplit(urljoin(url, value))
            if parts.netloc or not parts.path:
                continue
            target = resolve(dist, parts.path)
            if target is not None and target.suffix == ".html":
                tu = page_url(dist, target)
                if tu != url and tu in inbound:
                    inbound[tu].add(url)
    for url, srcs in inbound.items():
        if url != "/404.html" and len(srcs) < 2:
            err(f"{url} : liée depuis {len(srcs)} page(s) seulement")

    # Style des textes publiés (règles d'écriture du projet).
    # Mots et tournures interdits par les règles d'écriture (anglais et français) ; mots de sécurité
    # qui affirmeraient une propriété que le projet n'a pas.
    banned = re.compile(
        r"\b(découvrez|découvrir notre|plongez|libérez|révolutionnaires?|sans effort|transparente?s? pour|"
        r"puissante?s?|robustes?|nouvelle génération|de pointe|incontournables?|indispensables?|"
        r"dans un monde où|que vous soyez|ce n'est pas seulement|"
        r"seamless(ly)?|unlock|leverage|empower(s|ing)?|cutting-edge|game-?chang(er|ing)|elevate|"
        r"revolutionary|effortless(ly)?|powerful|robust|next-generation|in a world where|whether you're|"
        r"it'?s not just|delve|supercharge|"
        r"sécurisée?s?|certifiée?s?|inviolables?|indétectables?|diode de données|confidentiel par nature|"
        r"secure(d|ly)?|certified|tamper-proof|undetectable|data diode|military-grade|"
        # Confidentialité et sens unique au-delà de ce qui est vrai (relecture du 16 décembre 2026) :
        r"(never |nothing )?leaves? the room|no trace|stops there|by physics|matter of physics|"
        r"(ne )?quitte(r)? (pas )?la pièce|aucune trace|garde(nt)? la trace|s'y arrête|par la physique|"
        r"affaire de physique|honest status|statut honnête|"
        # Discours entreprises (relecture du 16 décembre 2026) : un canal autorisé, jamais un contournement ;
        # le transfert n'a pas besoin de liaison radio, les appareils gardent les leurs.
        r"interdite?s?\b[^.!]{0,80}?\bpassez|bypass(es|ed|ing)?|get(s|ting)? around|contourn\w*|"
        r"(forbidden|banned|prohibited)\b[^.!]{0,80}?\b(go through|use the screen)|"
        r"aucune onde radio|sans onde radio|no radio waves?|radio-free|sans radio|no radio(?! link)|"
        # SHA-256 dit l'intégrité, pas la confidentialité :
        r"SHA-256[^.!?;]{0,80}?\b(confidenti\w*|secrets?|secrète?s?|protégée?s?|protected)|"
        r"(confidenti\w*|secrets?|secrète?s?|protégée?s?|protected)\b[^.!?;]{0,80}?SHA-256|"
        # Promesses sur les brevets et les redevances, que personne n'a vérifiées :
        r"redevances?|royalt(y|ies)|royalty-free|no (licen[cs]e )?fees?|permission to ask|"
        r"autorisation à demander|libre de droits|patent-free|sans brevet)\b", re.I)
    emoji = re.compile("[\U0001F300-\U0001FAFF\u2600-\u26FF\u2700-\u27BF]")
    for url, p in pages.items():
        text = " ".join(p.text_parts).replace("\u2019", "'").replace("\u00a0", " ").replace("\u202f", " ")
        m = banned.search(text)
        if m:
            err(f"{url} : tournure bannie « {m.group(0)} »")
        e = emoji.search(text.replace("\u26A0", ""))
        if e:
            err(f"{url} : émoji « {e.group(0)} »")
        if "/faq/" not in url:
            for q in p.headings:
                if q.rstrip().endswith("?"):
                    err(f"{url} : titre en question rhétorique : {q}")

    print(f"pages HTML : {len(html_files)} ; liens internes vérifiés : {links_checked} ; "
          f"fichiers texte parcourus : {scanned}")
    print(f"poids total : {total} octets ({total / 1048576:.2f} Mio)")
    for w in warns:
        print(f"AVERTISSEMENT : {w}")
    for e in errors:
        print(f"ERREUR : {e}")
    print("RÉSULTAT : " + ("ÉCHEC" if errors else "OK") + f" ({len(errors)} erreur(s), {len(warns)} avertissement(s))")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
