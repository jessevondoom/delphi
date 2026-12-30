//! The team snapshot signature `.delphi-team/sig.json` (delphi SHARE-3, LAYER-8): a detached strict-Ed25519 signature over the
//! team repository's file list, in the sidecar shape of [`crate::bundle_sig`] (the same parser and size limit) under its own domain.
//!
//! [`verify`] takes the team id from the *verifier's* own pin, never from the repository. The only thing a key can sign here is a
//! [`Domain::team_snapshot`]. Whether the signer is in the pinned roster is the caller's decision, not this module's.

use crate::bundle_sig::BundleSig;
use crate::identity::Identity;
use crate::sig::{self, Domain};
use crate::{hash, Error, Result};

/// Sign the snapshot whose `files.txt` is `files` for `team`.
pub fn sign(who: &Identity, team: &str, files: &[u8], signed_at: &str) -> Result<BundleSig> {
    let files_hash = hash::of(files);
    let kid = who.did();
    let domain = Domain::team_snapshot(team, &kid, &files_hash, signed_at)?;
    Ok(BundleSig { kid, signed_at: signed_at.to_string(), hash: files_hash, sig: who.sign(&domain) })
}

/// Parse `sig_bytes`, check that it names the BLAKE3 of `files`, and verify it strictly over the domain built from the verifier's own
/// `team`. The caller then checks that `kid` is in the roster it pinned.
pub fn verify(team: &str, files: &[u8], sig_bytes: &[u8]) -> Result<BundleSig> {
    let car = BundleSig::parse(sig_bytes)?;
    if hash::of(files) != car.hash {
        return Err(Error::HashMismatch);
    }
    let domain = Domain::team_snapshot(team, &car.kid, &car.hash, &car.signed_at)?;
    sig::verify(&car.kid, &domain, &car.sig)?;
    Ok(car)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle_sig;

    const FILES: &[u8] = b"00 1 roles/builder.md\n";
    const AT: &str = "2026-12-25T08:00:00Z";

    fn who() -> Identity {
        Identity::from_seed([9; 32])
    }

    fn signed() -> String {
        sign(&who(), "acme-team", FILES, AT).unwrap().to_json()
    }

    #[test]
    fn share_3_a_signed_snapshot_verifies_and_its_domain_has_the_stated_shape() {
        let car = verify("acme-team", FILES, signed().as_bytes()).unwrap();
        assert_eq!(car.kid, who().did());
        let h = hash::of(FILES);
        assert_eq!(Domain::team_snapshot("acme-team", &car.kid, &h, AT).unwrap().as_str(), format!("delphi-team-snapshot-v1\nacme-team\n{}\n{h}\n{AT}", car.kid));
    }

    #[test]
    fn share_3_a_changed_team_list_key_or_time_each_fail() {
        let car = signed();
        assert_eq!(verify("other-team", FILES, car.as_bytes()), Err(Error::BadSignature));
        assert_eq!(verify("acme-team", b"changed", car.as_bytes()), Err(Error::HashMismatch));
        let other = Identity::from_seed([10; 32]).did();
        assert_eq!(verify("acme-team", FILES, car.replace(&who().did(), &other).as_bytes()), Err(Error::BadSignature));
        assert_eq!(verify("acme-team", FILES, car.replace(AT, "2026-12-25T08:00:01Z").as_bytes()), Err(Error::BadSignature));
    }

    #[test]
    fn share_3_a_bundle_signature_is_no_snapshot_and_a_snapshot_signature_is_no_bundle() {
        // The form a snapshot had before it got its own domain: a bundle named `delphi-team`, version `1`, over the same bytes.
        let bundle = bundle_sig::sign(&who(), "acme-team", "delphi-team", "1", FILES, AT).unwrap().to_json();
        bundle_sig::verify("acme-team", "delphi-team", "1", FILES, bundle.as_bytes()).expect("premise: it is a good bundle signature");
        assert_eq!(verify("acme-team", FILES, bundle.as_bytes()), Err(Error::BadSignature));
        assert_eq!(bundle_sig::verify("acme-team", "delphi-team", "1", FILES, signed().as_bytes()), Err(Error::BadSignature));
    }

    #[test]
    fn share_3_the_domain_rejects_field_injection() {
        let (kid, h) = (who().did(), hash::of(FILES));
        for team in ["", "acme\nx", "acme\n", "Acme", "acme team", &"a".repeat(33)] {
            assert_eq!(Domain::team_snapshot(team, &kid, &h, AT), Err(Error::BadField("team")), "{team:?}");
            assert!(sign(&who(), team, FILES, AT).is_err() && verify(team, FILES, signed().as_bytes()).is_err(), "{team:?}");
        }
        assert!(Domain::team_snapshot("acme", &format!("{kid}\n"), &h, AT).is_err());
        assert!(Domain::team_snapshot("acme", &kid, &format!("{h}\n"), AT).is_err());
        assert!(Domain::team_snapshot("acme", &kid, "blake3:00", AT).is_err());
        assert!(Domain::team_snapshot("acme", &kid, &h, &format!("{AT}\nx")).is_err());
    }
}
