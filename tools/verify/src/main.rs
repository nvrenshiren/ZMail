//! Independent verification of a Tauri signature against the project's pinned key.
use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use std::{env, error::Error, fs, path::Path};

const PIN: &str = include_str!("../../../docs/zmail.pub");
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn decode(input: &str) -> Result<String> {
    Ok(String::from_utf8(STANDARD.decode(input.trim())?)?)
}

fn check_fields(comment: &str, filename: &str, version: &Version) -> Result<()> {
    let field = |prefix: &str| -> Result<&str> {
        let mut values = comment.split('\t').filter_map(|s| s.strip_prefix(prefix));
        let value = values.next().ok_or("missing signed field")?;
        if value.is_empty() || values.next().is_some() {
            return Err("empty or duplicate signed field".into());
        }
        Ok(value)
    };
    if field("file:")? != filename || Version::parse(field("version:")?)? != *version {
        return Err("incorrect filename or version".into());
    }
    Ok(())
}

fn verify(data: &[u8], filename: &str, sig: &str, version: &Version, pin: &str) -> Result<()> {
    let key = PublicKey::decode(&decode(pin)?)?;
    let signature = Signature::decode(&decode(sig)?)?;
    key.verify(data, &signature, false)?;
    check_fields(signature.trusted_comment(), filename, version)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [file, sig, expected] = args.as_slice() else {
        return Err("usage: zmail-verify FILE FILE.sig EXPECTED_VERSION".into());
    };
    let name = Path::new(file)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid filename")?;
    let version = Version::parse(expected.to_str().ok_or("invalid version")?)?;
    verify(
        &fs::read(file)?,
        name,
        &fs::read_to_string(sig)?,
        &version,
        PIN,
    )?;
    println!("Verified {name} ({version})");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = b"ZMail detached signature verification sample";
    const SIGNATURE: &str = include_str!("../test-signature.txt");

    #[test]
    fn accepts_original_and_rejects_changes() -> Result<()> {
        let v = Version::parse("0.2.4-beta.1")?;
        let test = |data, sig: &str, key: &str| verify(data, "proof.dat", sig, &v, key);
        test(SAMPLE, SIGNATURE, PIN)?;
        assert!(test(b"changed", SIGNATURE, PIN).is_err());
        let changed = decode(SIGNATURE)?.replace("proof.dat", "other.dat");
        assert!(test(SAMPLE, &STANDARD.encode(changed), PIN).is_err());
        let mut wrong = decode(PIN)?;
        let mut bytes = STANDARD.decode(wrong.lines().nth(1).ok_or("invalid public key")?)?;
        bytes[12] ^= 1;
        wrong = format!(
            "{}\n{}\n",
            wrong.lines().next().ok_or("no comment")?,
            STANDARD.encode(bytes)
        );
        assert!(test(SAMPLE, SIGNATURE, &STANDARD.encode(wrong)).is_err());
        Ok(())
    }

    #[test]
    fn checks_signed_version_and_name() -> Result<()> {
        let v = Version::parse("0.2.4-beta.1")?;
        for c in [
            "file:proof.dat",
            "file:proof.dat\tversion:invalid",
            "file:proof.dat\tversion:0.2.4-beta.2",
            "file:proof.dat\tversion:0.2.4-beta.1\tversion:0.2.4-beta.1",
            "file:wrong.dat\tversion:0.2.4-beta.1",
        ] {
            assert!(check_fields(c, "proof.dat", &v).is_err());
        }
        Ok(())
    }
}
