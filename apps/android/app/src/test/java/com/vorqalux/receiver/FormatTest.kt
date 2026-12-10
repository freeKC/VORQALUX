package com.vorqalux.receiver

import com.vorqalux.receiver.core.Format
import org.junit.Assert.assertEquals
import org.junit.Test

class FormatTest {
    @Test
    fun bytesUseBinaryUnitsAndFrenchComma() {
        assertEquals("0 o", Format.bytes(0))
        assertEquals("1023 o", Format.bytes(1023))
        assertEquals("1,00 Kio", Format.bytes(1024))
        assertEquals("1,50 Kio", Format.bytes(1536))
        assertEquals("256 Kio", Format.bytes(262_144))
        assertEquals("1,00 Mio", Format.bytes(1_048_576))
        assertEquals("100 Mio", Format.bytes(104_857_600))
        assertEquals("1,00 Gio", Format.bytes(1L shl 30))
        assertEquals("10,0 Gio", Format.bytes(10L shl 30))
        assertEquals("-", Format.bytes(null))
    }

    @Test
    fun exactBytesGroupsThousands() {
        // Séparateur de milliers : espace fine insécable (U+202F), typographie française.
        assertEquals("1 048 576 octets", Format.exactBytes(1_048_576))
        assertEquals("0 octets", Format.exactBytes(0))
        assertEquals("999 octets", Format.exactBytes(999))
    }

    @Test
    fun rateHasExplicitUnitsAndUnknownIsDash() {
        assertEquals("-", Format.rate(null))
        assertEquals("0 o/s", Format.rate(0.0))
        assertEquals("512 o/s", Format.rate(512.0))
        assertEquals("29,3 Kio/s", Format.rate(30_000.0))
        assertEquals("-", Format.rate(Double.NaN))
    }

    @Test
    fun percentAndNumber() {
        assertEquals("42,3 %", Format.percent(0.4234))
        assertEquals("100 %", Format.percent(1.0, 0))
        assertEquals("-", Format.percent(null))
        assertEquals("29,9", Format.number(29.94))
        assertEquals("-", Format.number(null))
    }

    @Test
    fun durations() {
        assertEquals("0 s", Format.duration(0))
        assertEquals("12 s", Format.duration(12_999))
        assertEquals("3 min 05 s", Format.duration(185_000))
        assertEquals("1 h 02 min 03 s", Format.duration(3_723_000))
        assertEquals("-", Format.duration(null))
    }

    @Test
    fun etaIsUndeterminedWithoutPositiveRate() {
        assertEquals("indéterminée", Format.eta(1_000_000, null))
        assertEquals("indéterminée", Format.eta(1_000_000, 0.0))
        assertEquals("indéterminée", Format.eta(1_000_000, -3.0))
        assertEquals("indéterminée", Format.eta(null, 100.0))
        assertEquals("0 s", Format.eta(0, null))
        assertEquals("≈ 1 min 40 s", Format.eta(1_000_000, 10_000.0))
        // Plus d'un an : indéterminée plutôt qu'un chiffre absurde.
        assertEquals("indéterminée", Format.eta(Long.MAX_VALUE / 2, 1.0))
    }

    @Test
    fun exposureAndHex() {
        assertEquals("1/120 s (8,33 ms)", Format.exposure(8_333_333))
        assertEquals("1/60 s (16,67 ms)", Format.exposure(16_666_667))
        assertEquals("-", Format.exposure(-1))
        assertEquals("33,33 ms", Format.nanosAsMs(33_333_333))
        assertEquals("01234567 89abcdef", Format.groupedHex("0123456789abcdef"))
    }
}
