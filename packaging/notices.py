"""Collect local license notices for Linux dependencies in the locked Cargo graph."""
import json,subprocess,pathlib
graph=json.loads(subprocess.check_output(["cargo","metadata","--locked","--offline","--format-version","1","--filter-platform","x86_64-unknown-linux-gnu"]))
for pkg in sorted(graph['packages'],key=lambda p:p['name']):
    if not pkg['source'] and pkg['name'] != 'softbuffer': continue
    root=pathlib.Path(pkg['manifest_path']).parent
    print('\n',pkg['name'],pkg['version'],pkg['license'],pkg['repository'] or '')
    for path in sorted(root.iterdir()):
        if path.is_file() and path.name.upper().startswith(('LICENSE','LICENCE','COPYING','NOTICE','COPYRIGHT','UNLICENSE')):
            print(path.name,path.read_text(errors='replace'))

# Some workspace crates omit common root license files from published archives.
# Include the audited project-level notices once, with their source references.
extra=pathlib.Path(__file__).resolve().parent/'licenses'
if extra.exists():
    print('\nSupplementary workspace notices\n')
    for path in sorted(extra.rglob('*')):
        if path.is_file():
            print(path.relative_to(extra),path.read_text(errors='replace'))
