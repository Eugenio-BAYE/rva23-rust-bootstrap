// Tokens that are rare in real sources, for tests/lexer.sh. Not a program.
'a' 'é' '→' '😀' '\'' '\\' '\u{1F600}' '"' b'\'' b'"' b'\x7F'
'a 'r#fn 'static 'é été r#match _ __a a1
"" "\"" "\\" "a\
   b" "é→😀" b"\"" c"a" r"\" r#"a"b"# r##"a"#b"## br"\" br#"""# cr#"""#
"a"suffix 'a'suffix b"a"suffix r#"a"#suffix 1suffix 1.0suffix
0 1_000 0x1e 0xFFu8 0o17 0b1_0 0x1e+1 1u8 1f32 1_f64
1. 1.0 1.5e10 1e5 1E+5 1e-5 1e_5 2.0e-1_0f32 1.max(2) 1..2 1..=2 t.0.1 1._a
<<= >>= ..= ... -> => :: && || &&& $a $crate # ! ? ~ @ ^= %=
/**/ a /* /* */ ** / */ b /***/ c // d
/ * ([{}]) {[()]}
"\n\r\t\0\\\'\"\x7F\u{0}\u{7F}\u{80}\u{7FF}\u{800}\u{FFFF}\u{10000}\u{10_FFFF}é" b"\x80\xFF\n" c"\xFF\u{e9}é" cr"\n" br"\x"
"a \

    \n b\
	c" b"a\
  b" 340282366920938463463374607431768211455 18446744073709551616 0xFFFF_FFFF_FFFF_FFFF_FFFFu128 4294967296 '\u{D7FF}' '\x41' b'\n' b'\'' '\'' '߿' 'ࠀ'
