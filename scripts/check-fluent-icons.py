#!/usr/bin/env python3
"""Check exact pinned Fluent SVG provenance and one file per semantic role, offline."""
import hashlib
import json
from pathlib import Path
import re
from urllib.parse import quote
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / 'crates/ui-egui/icons/fluent'
SOURCE = ROOT / 'crates/ui-egui/src/icons.rs'
PIN = 'acc9fdaa5aa29883ff9acf9b5c944c18d2eb7331'
REPO = 'https://github.com/microsoft/fluentui-system-icons'
RAW = f'https://raw.githubusercontent.com/microsoft/fluentui-system-icons/{PIN}/'


def check():
    manifest = json.loads((ASSETS / 'manifest.json').read_text(encoding='utf-8'))
    assert manifest['schema'] == 'pho-typeset-fluent-icons/1'
    assert manifest['source'] == REPO and manifest['commit'] == PIN and manifest['license'] == 'MIT'
    source = SOURCE.read_text(encoding='utf-8')
    constants = re.findall(r'^pub const ([A-Z_]+): &str = "(fluent_[a-z0-9_]+)";', source, re.M)
    registration = re.findall(r'\(\s*([A-Z_]+),\s*include_bytes!\("\.\./icons/fluent/([^\"]+)"\),?\s*\)', source)
    icons = manifest['icons']
    assert len(icons) == len(constants) == len(registration) == len(set(role for role, _ in constants)) == len(set(role for role, _ in registration))
    assert set(icons) == {role for role, _ in constants} == {role for role, _ in registration}
    assert len({e['sha256'] for e in icons.values()}) == len(icons)
    assert len({e['runtime_name'] for e in icons.values()}) == len(icons)
    assert len({e['file'] for e in icons.values()}) == len(icons)
    assert set(p.name for p in ASSETS.glob('*.svg')) == {e['file'] for e in icons.values()}
    runtime = dict(constants)
    files = dict(registration)
    for role, entry in icons.items():
        assert entry['runtime_name'] == runtime[role]
        assert entry['file'] == files[role]
        assert entry['style'] == 'regular'
        assert re.fullmatch(r'ic_fluent_[a-z0-9_]+_24_regular\.svg', entry['file'])
        assert entry['source_path'].startswith('assets/') and entry['source_path'].endswith('/' + entry['file'])
        assert entry['source_url'] == RAW + quote(entry['source_path'], safe='/')
        data = (ASSETS / entry['file']).read_bytes()
        assert hashlib.sha256(data).hexdigest() == entry['sha256'], role
        tree = ET.fromstring(data)
        assert tree.tag == '{http://www.w3.org/2000/svg}svg'
        assert tree.get('viewBox') == '0 0 24 24', role
        assert all(el.tag.rsplit('}', 1)[-1] in ('svg', 'path', 'g', 'circle', 'rect', 'line', 'polygon', 'polyline', 'ellipse') for el in tree.iter()), role
        assert all('href' not in key for el in tree.iter() for key in el.attrib), role
    notice = (ASSETS / manifest['license_file']).read_text(encoding='utf-8').strip()
    assert notice.startswith('MIT License\n\nCopyright (c) 2020 Microsoft Corporation')
    assert notice in (ROOT / 'ATTRIBUTION.md').read_text(encoding='utf-8'), 'full asset licence must be in packaged attribution'
    print(f'Fluent icon manifest: {len(icons)} unique verified SVGs at {PIN[:12]}')


if __name__ == '__main__':
    check()
