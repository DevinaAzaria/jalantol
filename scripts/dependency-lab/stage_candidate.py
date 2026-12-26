#!/usr/bin/env python3
"""Patch only the two candidate requirements in a disposable CI checkout."""
import argparse
from pathlib import Path
import tomllib

def patch():
    manifest = Path("Cargo.toml")
    before=manifest.read_text()
    pairs=[
        ('rusqlite = { version = "0.34", optional = true, features = ["bundled-sqlcipher-vendored-openssl"] }',
         'rusqlite = { version = "=0.44.0", optional = true, features = ["bundled-sqlcipher-vendored-openssl", "fallible_uint"] }',1),
        ('zip = { version = "4", default-features = false }',
         'zip = { version = "=9.10.1", default-features = false }',2),
    ]
    for old,new,n in pairs:
        if before.count(old)!=n:
            raise SystemExit("baseline manifest differed; refusing candidate edit")
        before=before.replace(old,new)
    manifest.write_text(before)
    print("Candidate manifest staged (zip 9.10.1; rusqlite 0.44.0)")

def verify():
    lock = tomllib.loads(Path("Cargo.lock").read_text())
    expected={"zip":{"9.10.1"},"rusqlite":{"0.44.0"},"libsqlite3-sys":{"0.41.0"},
              "sqlcipher-src":{"421.0.0","422.0.0"},"sqlite-wasm-rs":{"0.7.1"}}
    for name,version in expected.items():
        versions={x["version"] for x in lock["package"] if x["name"]==name}
        if {v.split("+")[0] for v in versions} != version:
            raise SystemExit(f"unexpected locked version for {name}: {versions}")
        print(f"{name}: {sorted(versions)}")
    # Distinguish native and target-specific locked C source versions. The
    # target-specific cargo tree and runtime probe enforce which is built.
    for owner, expected_version in [("libsqlite3-sys","421.0.0"),("sqlite-wasm-rs","422.0.0")]:
        package=next(p for p in lock["package"] if p["name"]==owner)
        deps=[d.split(" ")[1].split("+")[0] for d in package.get("dependencies",[]) if d.startswith("sqlcipher-src ")]
        if deps != [expected_version]:
            raise SystemExit(f"unexpected SQLCipher dependency edge for {owner}: {deps}")
        print(f"lock edge: {owner} -> sqlcipher-src {expected_version}")
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--verify-lock",action="store_true");a=p.parse_args()
    verify() if a.verify_lock else patch()
