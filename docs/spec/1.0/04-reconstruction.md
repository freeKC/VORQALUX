# 4. Reconstruction family: RaptorQ (DN-3)

[Contents](README.md) · previous: [3. Contents and manifest](03-content.md) · next: [5. Optical profile FF1](05-optical-ff1.md)

## 4.1 Identification

The octet 9 of the manifest names the reconstruction family. Value 1 means "RaptorQ of [RFC6330]
with the parameters of Section 4.2", and will keep this meaning. It is the only family in service.
The choice of the family that a future public profile will require is not made
([Section 13](13-path-to-1.0.md)).

A manifest that names another family is refused as a whole (CM-4). No default family is assumed, and
no decoder is tried blindly (ADR 0017).

## 4.2 Parameters

Each record is one independent RaptorQ object, with these parameters in the terms of [RFC6330],
section 4.4.1.2:

| Parameter | Value |
|---|---|
| `F`, transfer length | `262144 + 32 * d` octets ([Section 3.5](03-content.md#35-record)) |
| `T`, symbol size | 256 octets |
| `Z`, number of source blocks | 1 |
| `N`, number of sub-blocks | 1 |
| `Al`, symbol alignment | 4 |
| SBN, source block number | 0 |

It follows that `K = ceil(F / 256) = 1024 + ceil(d / 8)`, between 1024 and 1028, and that the
extended source block has `K' = 1032` symbols in every case ([RFC6330], section 5.6, table 2). These
parameters are fixed: they are never transmitted as such, and the object transmission information of
the RFC is not sent.

**FC-1** (S, R): An implementation MUST use exactly the parameters above. An implementation built on
a library that derives its own parameters from `F` has to override them.

## 4.3 From ESI to symbol

- For `0 <= ESI < K`, the symbol is the source symbol: octets `256 * ESI` to `256 * ESI + 255` of
  the record, completed with zeros after the end of the record.
- For `ESI >= K`, the symbol is the repair symbol that [RFC6330] (section 5.3) defines for the
  internal symbol identifier `ISI = ESI + (K' - K)`.

The first repair symbol has therefore `ESI = K`, not `K'`. The `K' - K` padding symbols of the RFC
are never sent. The ESI has 24 bits.

**FC-2** (S): Each symbol sent MUST be the one that this section defines for its ESI.

**FC-3** (S): A sender MUST complete the last source symbol of the record with zeros.

## 4.4 Decoding

Any set of symbols whose equations have full rank rebuilds the record. `K` distinct symbols are
usually enough, but not always; a receiver has to be ready to wait for more.

**FC-4** (R): When decoding fails for lack of rank, a receiver MUST keep waiting for further
symbols; it MUST NOT treat the failure as the end of the transfer.

**FC-5** (R): A receiver MUST NOT treat a successful decoding as proof that the record is right.
Only the checks of CM-7 and CM-8 decide.
