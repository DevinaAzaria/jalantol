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
         'rusqlite = { version = "=0.44.0", optional = true, features = ["bundled-sqlcipher-vendored-openssl"] }',1),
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
    expected={"zip":"9.10.1","rusqlite":"0.44.0","libsqlite3-sys":"0.41.0","sqlcipher-src":"421.0.0"}
    for name,version in expected.items():
        versions={x["version"] for x in lock["package"] if x["name"]==name}
        if len(versions)!=1 or next(iter(versions)).split("+")[0]!=version:
            raise SystemExit(f"unexpected locked version for {name}: {versions}")
        print(f"{name}: {next(iter(versions))}")
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--verify-lock",action="store_true");a=p.parse_args()
    verify() if a.verify_lock else patch()
