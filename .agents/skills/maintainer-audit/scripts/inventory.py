"""Emit a CycloneDX component inventory from tracked inputs, without installing packages."""

import json
import re
import subprocess
import tomllib
from collections import defaultdict
from pathlib import Path


components = {}


def add(kind, name, version, origin, **facts):
    key = (kind, facts.get('ecosystem', ''), name, version)
    component = components.setdefault(key, {
        'type': kind, 'name': name, 'version': version, 'properties': [],
    })
    for field, value in {'origin': origin, **facts}.items():
        if value:
            component['properties'].append({'name': f'kiseri:{field}', 'value': str(value)})


def cargo(lock):
    manifest = lock.with_name('Cargo.toml')
    data = json.loads(subprocess.check_output([
        'cargo', 'metadata', '--format-version', '1', '--offline', '--locked',
        '--all-features', '--manifest-path', str(manifest),
    ]))
    packages = {p['id']: p for p in data['packages']}
    direct = defaultdict(set)
    for node in data['resolve']['nodes']:
        if node['id'] in data['workspace_members']:
            for dep in node['deps']:
                for edge in dep['dep_kinds']:
                    direct[dep['pkg']].add(packages[node['id']]['name'] + ':' + (edge['kind'] or 'normal'))
    locked = tomllib.loads(lock.read_text())['package']
    if {(p['name'], p['version'], p.get('source')) for p in locked} != {
        (p['name'], p['version'], p['source']) for p in packages.values()
    }:
        raise ValueError(f'{lock}: reconcile metadata and lock entries before reporting')
    for key, p in packages.items():
        if not p['source']:
            continue
        if p['source'] != 'registry+https://github.com/rust-lang/crates.io-index':
            raise ValueError(f'{lock}: review non-registry source before exporting')
        add('library', p['name'], p['version'], lock, ecosystem='cargo',
            consumers=','.join(sorted(direct[key])) or 'transitive', license=p['license'],
            msrv=p['rust_version'], links=p['links'],
            targets=','.join(sorted({k for t in p['targets'] for k in t['kind'] if k in ('custom-build', 'proc-macro')})))


def javascript(lock):
    if lock.name == 'pnpm-lock.yaml':
        # pnpm can store its own runtime and the application in separate YAML documents.
        docs = json.loads(subprocess.check_output([
            'ruby', '-ryaml', '-rjson', '-e',
            'puts JSON.generate(YAML.safe_load_stream(File.read(ARGV.fetch(0))))', str(lock),
        ]))
        for i, doc in enumerate(docs):
            for spec in doc['packages']:
                name, version = spec.rsplit('@', 1)
                add('library', name, version, f'{lock}#{i + 1}', ecosystem='npm')
    else:
        for path, pkg in json.loads(lock.read_text())['packages'].items():
            if path:
                add('library', pkg.get('name', path.split('node_modules/')[-1]), pkg['version'],
                    lock, ecosystem='npm', license=pkg.get('license'))


files = subprocess.check_output(['git', 'ls-files', '-z']).decode().split('\0')
for filename in files:
    path = Path(filename)
    if path.name == 'Cargo.lock':
        cargo(path)
    elif path.name in ('pnpm-lock.yaml', 'package-lock.json'):
        javascript(path)
    elif filename.startswith(('.github/workflows/', '.github/actions/')) and path.suffix in ('.yml', '.yaml'):
        text = path.read_text()
        for name, ref in re.findall(r'(?m)^\s*(?:- )?uses:\s*([^\s@]+)@([^\s#]+)', text):
            add('application', name, ref, path, ecosystem='github-actions')
        for group in re.findall(r'(?m)^\s*tool:\s*(\S+)', text):
            for tool in group.split(','):
                add('application', tool, 'unspecified', path, ecosystem='ci-tool')
    elif path.name in ('Dockerfile', 'compose.yaml'):
        text = path.read_text()
        args = dict(re.findall(r'(?m)^ARG (\w+)=(\S+)', text))
        for image in re.findall(r'(?m)^\s*(?:FROM|image:)\s+(\S+)', text):
            image = re.sub(r'\$\{(\w+)(?::-([^}]+))?\}', lambda m: args.get(m[1], m[2]), image)
            name, version = image.rsplit(':', 1)
            add('container', name, version, path)

print(json.dumps({'bomFormat': 'CycloneDX', 'specVersion': '1.5', 'version': 1,
                  'components': [components[key] for key in sorted(components)]}, separators=(',', ':')))
