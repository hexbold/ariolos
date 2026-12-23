#!/usr/bin/env python3
"""Assemble the public Electron source companion without checking out all of Chromium."""
import argparse
import base64
import gzip
import hashlib
import io
import json
from pathlib import Path
import subprocess
import tarfile
import tempfile


HERE = Path(__file__).resolve().parent
LOCK = json.loads((HERE / 'sources.lock.json').read_text(encoding='utf-8'))
ROOT = 'electron-' + LOCK['electron']['version'] + '-runtime-sources'
GITILES = 'https://chromium.googlesource.com/'
LIMIT = 128 * 1024 * 1024
DOCUMENTS = ('README.md', 'sources.lock.json')


def sources():
    """Each path is relative to src. Only codeload inserts a top-level directory."""
    electron = LOCK['electron']
    commit = electron['commit']
    yield ('electron', electron['tree'], f'https://codeload.github.com/electron/electron/tar.gz/{commit}')
    for path, dep in LOCK['external'].items():
        yield path, dep['tree'], f"{GITILES}{dep['repository']}/+archive/{dep['commit']}.tar.gz"
    repo = GITILES + 'chromium/src/'
    commit = LOCK['chromium']['commit']
    for path, oid in LOCK['trees'].items():
        yield path, oid, f'{repo}+archive/{commit}/{path}.tar.gz'
    for path, oid in LOCK['blobs'].items():
        yield path, oid, f'{repo}+/{commit}/{path}?format=TEXT'


def cached(directory, path, url, offline):
    blob = path in LOCK['blobs']
    target = directory / (path.replace('/', '_') + ('.blob' if blob else '.tar.gz'))
    if target.is_symlink():
        raise ValueError(f'Unexpected symlink in cache at {target}')
    if not target.is_file():
        if offline:
            raise FileNotFoundError(f'Missing cached {target.name}')
        print(f'Fetching {path}', flush=True)
        data = subprocess.check_output([
            'curl', '-q', '--proto', '=https', '--proto-redir', '=https', '--fail',
            '--silent', '--show-error', '--location', '--retry', '2',
            '--connect-timeout', '15', '--max-time', '180', '--max-filesize', str(LIMIT), url
        ])
        if blob:
            data = base64.b64decode(data.strip(), validate=True)
        with target.open('xb') as handle:
            handle.write(data)
    if target.stat().st_size > LIMIT:
        raise ValueError(f'Unexpected size for {path}')
    return target


# Git identifies the uncompressed files, modes and sorted tree entries. Gitiles
# can emit distinct gzip streams for the exact same tree.
def object_digest(kind, data):
    return hashlib.sha1(kind + b' ' + str(len(data)).encode() + b'\0' + data).digest()


def tree_digest(entries):
    content = bytearray()
    for name in sorted(entries):
        value = entries[name]
        if isinstance(value, dict):
            mode, digest = b'40000', tree_digest(value)
        else:
            mode, digest = value
        content += mode + b' ' + name.rstrip(b'/') + b'\0' + digest
    return object_digest(b'tree', content)


def add_entry(tree, path, mode, digest):
    *parts, filename = path.encode().split(b'/')
    for part in parts:
        tree = tree.setdefault(part + b'/', {})
    if filename in tree or filename + b'/' in tree:
        raise ValueError(f'duplicate path {path}')
    tree[filename] = (mode, digest)


def checked(actual, expected, path):
    if actual != expected:
        raise ValueError(f'Content mismatch at {path}, expected {expected}, got {actual}')


def read_member(archive, member):
    name = member.name
    if any(p in ('', '.', '..') for p in name.split('/')) or '\\' in name or '\n' in name:
        raise ValueError(f'Unsafe archive name {name!r}')
    blink_link = 'core/GEMINI.md'
    if member.issym() and member.linkname == 'AGENTS.md' and name in (
        blink_link, ROOT + '/src/third_party/blink/renderer/' + blink_link
    ):
        return b'120000', member.linkname.encode()
    if not member.isfile() or not 0 <= member.size <= LIMIT:
        raise ValueError(f'Unexpected member {name}')
    with archive.extractfile(member) as handle:
        return (b'100755' if member.mode & 0o111 else b'100644'), handle.read()


def files(directory, offline):
    for path, oid, url in sources():
        source = cached(directory, path, url, offline)
        if path in LOCK['blobs']:
            data = source.read_bytes()
            checked(object_digest(b'blob', data).hex(), oid, path)
            yield path, b'100644', data
            continue
        tree = {}
        prefix = 'electron-' + LOCK['electron']['commit'] + '/' if path == 'electron' else ''
        with tarfile.open(source, 'r:gz') as archive:
            for member in archive:
                if member.isdir():
                    continue
                if not member.name.startswith(prefix):
                    raise ValueError(f'Unexpected prefix for {member.name}')
                name = member.name[len(prefix):]
                mode, data = read_member(archive, member)
                digest = object_digest(b'blob', data)
                add_entry(tree, name, mode, digest)
                full = path + '/' + name
                if full in LOCK['verify']:
                    checked(digest.hex(), LOCK['verify'][full], full)
                yield full, mode, data
        checked(tree_digest(tree).hex(), oid, path)


def write_member(archive, path, mode, data):
    member = tarfile.TarInfo(ROOT + '/' + path)
    member.mode = int(mode, 8) & 0o777
    if mode == b'120000':
        member.type = tarfile.SYMTYPE
        member.linkname = data.decode()
        member.mode = 0o777
        archive.addfile(member)
    else:
        member.size = len(data)
        archive.addfile(member, io.BytesIO(data))


def verify(source):
    """Check all distributed paths and Git objects without any network or cache."""
    roots = dict((path, oid) for path, oid, _ in sources() if path not in LOCK['blobs'])
    trees = {root: {} for root in roots}
    remaining = set(LOCK['verify']) | set(LOCK['blobs'])
    documents = set(DOCUMENTS)
    count = 0
    with tarfile.open(source, 'r:gz') as archive:
        for member in archive:
            mode, data = read_member(archive, member)
            if member.mode != (0o777 if member.issym() else int(mode, 8) & 0o777):
                raise ValueError(f'Unexpected permissions at {member.name}')
            top, _, name = member.name.partition('/')
            checked(top, ROOT, member.name)
            if name in documents:
                documents.remove(name)
                if data != (HERE / name).read_bytes() or mode != b'100644':
                    raise ValueError(f'Unexpected document {name}')
                continue
            folder, _, path = name.partition('/')
            checked(folder, 'src', member.name)
            digest = object_digest(b'blob', data)
            if path in LOCK['blobs'] or path in LOCK['verify']:
                remaining.remove(path)
                checked(digest.hex(), LOCK['blobs'].get(path) or LOCK['verify'][path], path)
            if path in LOCK['blobs']:
                checked(mode, b'100644', path)
            else:
                root = path.rpartition('/')[0]
                while root and root not in roots:
                    root = root.rpartition('/')[0]
                if not root:
                    raise ValueError(f'Unlisted path {path}')
                add_entry(trees[root], path[len(root) + 1:], mode, digest)
            count += 1
    if remaining or documents:
        raise ValueError(f'Missing required files {sorted(remaining | documents)}')
    for root, oid in roots.items():
        checked(tree_digest(trees[root]).hex(), oid, root)
    print(f'Verified {count} files in {len(roots)} Git trees and {len(LOCK["blobs"])} individual blobs.')


def build(directory, offline):
    directory.mkdir(parents=True, exist_ok=True)
    name = ROOT + '.tar.gz'
    with tempfile.TemporaryDirectory(dir=directory) as work:
        source = Path(work) / name
        with source.open('wb') as stream, gzip.GzipFile(
            filename='', mode='wb', fileobj=stream, compresslevel=5, mtime=0
        ) as compressed, tarfile.open(fileobj=compressed, mode='w|', format=tarfile.GNU_FORMAT) as archive:
            for document in DOCUMENTS:
                write_member(archive, document, b'100644', (HERE / document).read_bytes())
            for path, mode, data in files(directory, offline):
                write_member(archive, 'src/' + path, mode, data)
        verify(source)
        checksum = hashlib.sha256(source.read_bytes()).hexdigest() + '  ' + name + '\n'
        sums = Path(work) / (name + '.sha256')
        sums.write_text(checksum, encoding='ascii')
        source.replace(directory / name)
        sums.replace(directory / sums.name)
        print(checksum, end='')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument('--output', type=Path, help='dedicated download cache and output directory')
    action.add_argument('--verify', type=Path, help='verify a finished archive offline')
    parser.add_argument('--offline', action='store_true', help='require cached upstream inputs')
    args = parser.parse_args()
    if args.verify:
        verify(args.verify)
    else:
        build(args.output, args.offline)
