# 9. Classification of the delivered content

[Contents](README.md) · previous: [8. Sender behaviour](08-sender.md) · next: [10. Registries](10-registries.md)

> This section is **informative** (ADR 0019): it describes how the released receivers recognise a
> text or a link in a delivered file. It changes nothing in the transport, and a receiver may
> deliver every content as a plain file. The rules are written here exactly, so that two receivers
> that choose to follow them agree. The requirements on what a receiver may do with a link are RX-17
> to RX-19, in [Section 7.6](07-receiver.md#76-delivery).

## 9.1 Principle

The protocol transfers files only. A shared text or link travels as a file whose name ends with
`.txt`. After the final verification, the receiver classifies the file as **file**, **text** or
**link**. The function uses only the cleaned name ([Section 3.7](03-content.md#37-cleaned-name),
applied exactly) and the octets of the content. It reads no network and resolves no name.

## 9.2 Rule

1. The content is a **file** unless all of these hold:
   - the cleaned name has at least 4 octets and ends with `.txt`, ASCII case ignored;
   - its size is at most 65536 octets, byte order mark included;
   - after removal of one leading UTF-8 byte order mark (`EF BB BF`) if present, the octets are
     valid UTF-8.
2. Otherwise, remove the leading and trailing ASCII blanks: space, tab, line feed, form feed,
   carriage return. If the result is an accepted link ([Section 9.3](#93-accepted-links)), the
   content is a **link**.
3. Otherwise it is a **text**. The text is the decoded content without the byte order mark; its
   blanks are kept.

An empty `.txt` file, or one made of blanks only, is therefore a text. A file whose whole name is
`.txt` is a file, because its cleaned name is `txt`.

## 9.3 Accepted links

The string is accepted if all the conditions hold. They are narrower than the syntax of [RFC3986]:
no user information, a strict host, and a small set of characters.

- **Characters and length.** At most 2048 octets, all between `0x21` and `0x7E`.
- **Scheme.** `http://` or `https://`, ASCII case ignored. No other scheme.
- **Authority.** It runs up to the first `/`, `?` or `#`, or to the end of the string. It contains
  no `@`. It is a host, optionally followed by `:` and a port.
- **Port.** 1 to 5 decimal digits, value from 1 to 65535. Leading zeros are accepted. `:` without
  digits is refused.
- **Named host.** At most 253 octets; labels separated by dots; each label has 1 to 63 octets among
  letters, digits and hyphen, and neither starts nor ends with a hyphen. No empty label, hence no
  leading or trailing dot. If the last label contains only digits, or starts with `0x` (case
  ignored), the whole host has to be a canonical IPv4 address: exactly four decimal numbers from 0
  to 255, without leading zero. Labels that start with `xn--` are not checked further.
- **IPv6 host.** Between brackets, in the text forms of [RFC4291], section 2.2: eight groups of 1 to
  4 hexadecimal digits separated by `:`, or fewer with exactly one `::`, which stands for at least
  one group of zeros. The last two groups may be written as a canonical IPv4 address. No zone
  identifier. Addresses in `::ffff:0:0/96` and in `::/96` are refused in any spelling, except `::1`.
- **Rest.** What follows the authority may be empty. The path contains `/` and the characters below;
  the query, after the first `?`, and the fragment, after the first `#`, contain also `/` and `?`.
  Characters: letters, digits, `-._~!$&'()*+,;=:@`, and `%` followed by two hexadecimal digits. A
  second `#` is refused, and so are `[`, `]` and `\` outside the host.

The accepted link is the string itself, with the scheme in lower case and nothing else changed. The
host to display is the host in lower case ASCII, brackets included for IPv6, without the port.

## 9.4 Display of a text

A text comes from an unknown sender. For display only, each of these characters is replaced by
U+FFFD:

- the control characters (Unicode category Cc), except line feed, tab, and a carriage return
  immediately followed by a line feed;
- the format characters (category Cf of Unicode 16.0.0) and the whole range U+E0000 to U+E007F,
  except U+00AD, U+200C and U+200D.

The ranges are, in hexadecimal: 00AD, 0600-0605, 061C, 06DD, 070F, 0890-0891, 08E2, 180E, 200B-200F,
202A-202E, 2060-2064, 2066-206F, FEFF, FFF9-FFFB, 110BD, 110CD, 13430-1343F, 1BCA0-1BCA3,
1D173-1D17A, E0000-E007F, minus the three exceptions.

A copy or share action uses the text as received, not the displayed form.

## 9.5 Files

The original file stays delivered as usual, whatever its class. The test cases are in
`crates/rx/tests/contenu_livre/` ([Annex A.6](annex-a-test-values.md#a6-delivered-content)).
