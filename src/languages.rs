// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of languages, from the codes that video files use.

/// Two letters (ISO 639-1), three letters (ISO 639-2, sometimes in two versions) and the name.
const LANGUAGES: &[(&str, &[&str], &str)] = &[
	("ar", &["ara"], "Arabic"),
	("bg", &["bul"], "Bulgarian"),
	("bn", &["ben"], "Bengali"),
	("ca", &["cat"], "Catalan"),
	("cs", &["ces", "cze"], "Czech"),
	("da", &["dan"], "Danish"),
	("de", &["deu", "ger"], "German"),
	("el", &["ell", "gre"], "Greek"),
	("en", &["eng"], "English"),
	("es", &["spa"], "Spanish"),
	("et", &["est"], "Estonian"),
	("eu", &["eus", "baq"], "Basque"),
	("fa", &["fas", "per"], "Persian"),
	("fi", &["fin"], "Finnish"),
	("fr", &["fra", "fre"], "French"),
	("gl", &["glg"], "Galician"),
	("he", &["heb"], "Hebrew"),
	("hi", &["hin"], "Hindi"),
	("hr", &["hrv"], "Croatian"),
	("hu", &["hun"], "Hungarian"),
	("id", &["ind"], "Indonesian"),
	("is", &["isl", "ice"], "Icelandic"),
	("it", &["ita"], "Italian"),
	("ja", &["jpn"], "Japanese"),
	("ko", &["kor"], "Korean"),
	("la", &["lat"], "Latin"),
	("lt", &["lit"], "Lithuanian"),
	("lv", &["lav"], "Latvian"),
	("ms", &["msa", "may"], "Malay"),
	("nb", &["nob"], "Norwegian Bokmål"),
	("nl", &["nld", "dut"], "Dutch"),
	("nn", &["nno"], "Norwegian Nynorsk"),
	("no", &["nor"], "Norwegian"),
	("pl", &["pol"], "Polish"),
	("pt", &["por"], "Portuguese"),
	("ro", &["ron", "rum"], "Romanian"),
	("ru", &["rus"], "Russian"),
	("sk", &["slk", "slo"], "Slovak"),
	("sl", &["slv"], "Slovenian"),
	("sr", &["srp"], "Serbian"),
	("sv", &["swe"], "Swedish"),
	("ta", &["tam"], "Tamil"),
	("te", &["tel"], "Telugu"),
	("th", &["tha"], "Thai"),
	("tr", &["tur"], "Turkish"),
	("uk", &["ukr"], "Ukrainian"),
	("ur", &["urd"], "Urdu"),
	("vi", &["vie"], "Vietnamese"),
	("zh", &["zho", "chi"], "Chinese"),
];

/// "English" for "en", "eng" or "en-US". Unknown codes stay as they are.
pub fn name(code: &str) -> &str {
	let main = code.split(['-', '_']).next().unwrap_or(code);
	LANGUAGES
		.iter()
		.find(|(short, long, _)| {
			short.eq_ignore_ascii_case(main) || long.iter().any(|l| l.eq_ignore_ascii_case(main))
		})
		.map_or(code, |(_, _, name)| name)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn finds_every_kind_of_code() {
		for code in ["en", "eng", "en-US", "ENG"] {
			assert_eq!(name(code), "English");
		}
		assert_eq!(name("ger"), "German");
		assert_eq!(name("tlh"), "tlh");
	}
}
