"""Lot « résonance » — portage Python, LECTURE SEULE de l'ordre d'émission de crates/sched.

Le labo ne dépend jamais de crates/sched (règle du labo) : ce module ré-écrit à l'identique la
mécanique de `crates/sched/src/policy.rs` (Core::next, advance, Geometry) pour les politiques
P0Carousel, InterleavedPolicy, StaggeredPolicy et JointPolicy, et l'affectation des paquets aux
tuiles de `crates/sched/src/broadcast.rs` (18 paquets consécutifs par mise à jour de voie,
tuiles 0..17 en ordre ligne-major). R1sAffinePolicy (permutation affine des blocs par tour,
tirée par SHA-256) n'est pas portée : elle ne change pas la position d'un rang dans une visite.

Contrôles : test_resonance.py compare le portage P0 à une énumération littérale du DOSSIER §7.1
(même méthode que crates/sched/tests/p0_order.rs) et retrouve les `current_block` du bilan
émetteur de l'essai 2.
"""
MAX_ESI = 0xFFFFFF
FRAGMENTS = 8
MANIFEST_PERIOD = 16
LANES = 4
B, H, V, D = 0, 1, 2, 3
CUMULATIVE = (0, 1, 3, 5)


class Geometry:
    def __init__(self, c, k, esi_limit=MAX_ESI):
        self.c = c
        self.k = k
        self.r = -(-k // 4)
        self.esi_limit = esi_limit

    @property
    def visit(self):
        return self.k + self.r

    def lane_offset(self, lane):
        return lane * self.c // 4

    def staggered_offset(self, lane):
        return CUMULATIVE[lane] * self.c // 7

    def staggered_rank_phase(self, lane):
        return CUMULATIVE[lane] * self.visit // 7

    def repair_base(self, lane, epoch):
        return self.k + (4 * epoch + lane) * self.r

    def epoch_fits(self, lane, epoch):
        return self.repair_base(lane, epoch) + self.r - 1 <= self.esi_limit

    def max_epoch(self, lane):
        room = self.esi_limit + 1 - self.k - self.r - lane * self.r
        return room // (4 * self.r)

    def esi(self, lane, epoch, symbol):
        if symbol < self.k:
            return symbol
        j = symbol - self.k
        if j >= self.r or not self.epoch_fits(lane, epoch):
            return None
        return self.repair_base(lane, epoch) + j

    def next_epoch(self, lane, epoch):
        nxt = epoch + 1
        return nxt if self.epoch_fits(lane, nxt) else 0


class LaneState:
    __slots__ = ("cycle", "epoch", "block_pos", "symbol", "frag", "slot")

    def __init__(self):
        self.cycle = 0
        self.epoch = 0
        self.block_pos = 0
        self.symbol = 0
        self.frag = 0
        self.slot = 0


class Policy:
    """kind ∈ {'p0', 'interleaved', 'staggered', 'joint'} ; window pour les trois derniers."""

    def __init__(self, geom, kind="p0", window=1):
        self.g = geom
        self.kind = kind
        self.window = window
        self.order = {"p0": "block", "interleaved": "inter", "staggered": "inter", "joint": "joint"}[kind]
        self.lanes = [LaneState() for _ in range(LANES)]
        self.rank_phase = [0] * LANES
        self.slice = [geom.visit] * LANES
        if kind == "staggered":
            self.rank_phase = [geom.staggered_rank_phase(l) for l in range(LANES)]
        if kind == "joint":
            nb = -(-geom.visit // 7)
            self.slice = [nb, 2 * nb, 2 * nb, 2 * nb]
            self.rank_phase = [0, 1, 3, 5]

    def block_of(self, lane, pos):
        g = self.g
        if self.kind in ("p0", "interleaved"):
            return (g.lane_offset(lane) + pos) % g.c
        if self.kind == "staggered":
            return (g.staggered_offset(lane) + pos) % g.c
        return pos

    def _joint_epoch_rank(self, lane, cycle, symbol):
        nb = self.slice[B]
        unit = (cycle % 7 + self.rank_phase[lane]) % 7
        rank = ((unit * nb + symbol) % (7 * nb)) % self.g.visit
        epochs = self.g.max_epoch(lane) + 1
        return cycle % epochs, rank

    def next(self, lane):
        """Paquet du slot courant : ('M', frag) ou ('D', bloc, esi, frag, rang, cycle)."""
        g = self.g
        st = self.lanes[lane]
        slot = st.slot
        st.slot += 1
        if slot % MANIFEST_PERIOD == 0:
            return ("M", (slot // MANIFEST_PERIOD) % FRAGMENTS)
        block = self.block_of(lane, st.block_pos)
        if self.order == "joint":
            epoch, rank = self._joint_epoch_rank(lane, st.cycle, st.symbol)
        else:
            rank = (st.symbol + self.rank_phase[lane]) % g.visit
            epoch = st.epoch
        esi = g.esi(lane, epoch, rank)
        if esi is None:
            esi = 0
        frag = st.frag
        cycle = st.cycle
        self._advance(lane, st)
        if self.order == "joint":
            st.epoch = self._joint_epoch_rank(lane, st.cycle, st.symbol)[0]
        return ("D", block, esi, frag, rank, cycle)

    def _advance(self, lane, st):
        g = self.g
        visit = self.slice[lane]
        st.frag += 1
        if st.frag < FRAGMENTS:
            return
        st.frag = 0
        c = g.c
        if self.order == "block":
            st.symbol += 1
            if st.symbol < visit:
                return
            st.symbol = 0
            st.block_pos += 1
            if st.block_pos < c:
                return
        else:
            w = self.window
            base = st.block_pos - st.block_pos % w
            width = min(w, c - base)
            j = st.block_pos - base + 1
            if j < width:
                st.block_pos = base + j
                return
            st.symbol += 1
            if st.symbol < visit:
                st.block_pos = base
                return
            st.symbol = 0
            st.block_pos = base + width
            if st.block_pos < c:
                return
        st.block_pos = 0
        st.cycle += 1
        st.epoch = g.next_epoch(lane, st.epoch)


def spec_p0_stream(c, k, lane, slots, limit=MAX_ESI):
    """Énumération littérale du DOSSIER §7.1 (boucles imbriquées puis slots manifeste),
    indépendante de la machine à états ci-dessus. Renvoie des tuples comparables à next()."""
    r = -(-k // 4)
    data = []
    offset = lane * c // 4
    e = 0
    cycle = 0
    while len(data) < slots:
        for i in range(c):
            block = (offset + i) % c
            esis = list(range(k)) + [k + (4 * e + lane) * r + j for j in range(r)]
            for rank, esi in enumerate(esis):
                for f in range(FRAGMENTS):
                    data.append(("D", block, esi, f, rank, cycle))
            if len(data) >= slots:
                break
        nxt_last = k + (4 * (e + 1) + lane) * r + r - 1
        e = 0 if nxt_last > limit else e + 1
        cycle += 1
    out = []
    it = iter(data)
    for s in range(slots):
        if s % MANIFEST_PERIOD == 0:
            out.append(("M", (s // MANIFEST_PERIOD) % FRAGMENTS))
        else:
            out.append(next(it))
    return out
