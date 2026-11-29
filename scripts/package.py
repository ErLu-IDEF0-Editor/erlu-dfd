#!/usr/bin/env python3
"""Package one already-built native target; does not publish or sign artifacts."""
import argparse,pathlib,shutil,plistlib,subprocess,os,tomllib
p=argparse.ArgumentParser();p.add_argument('--target',required=True);p.add_argument('--binary');p.add_argument('--appimage',action='store_true');a=p.parse_args()
root=pathlib.Path(__file__).resolve().parent.parent;out=root/'dist';out.mkdir(exist_ok=True)
product = 'erlu-dfd'
label = 'DFD'
version = tomllib.loads((root/'Cargo.toml').read_text())['workspace']['package']['version']
executable = product + ('.exe' if 'windows' in a.target else '')
windows='windows' in a.target;mac='apple' in a.target
target_root=pathlib.Path(os.environ.get('CARGO_TARGET_DIR',str(root/'target')))
if not target_root.is_absolute():target_root=root/target_root
binary=pathlib.Path(a.binary) if a.binary else target_root/a.target/'release'/executable
if not binary.exists():raise SystemExit(f'Missing binary: {binary}')
name=f'{product}-{a.target}';stage=out/name
if stage.exists():shutil.rmtree(stage)
if mac:
 app=stage/f'{product}.app'/'Contents';dest=app/'MacOS';dest.mkdir(parents=True)
 (app/'Resources').mkdir();shutil.copy2(binary,dest/product)
 (app/'Info.plist').write_bytes(plistlib.dumps({'CFBundleExecutable':product,'CFBundleIdentifier':f'com.gregorybednov.{product}','CFBundleName':f'erlu {label}','CFBundleVersion':version,'CFBundleShortVersionString':version,'CFBundlePackageType':'APPL','NSHighResolutionCapable':True,'CFBundleDocumentTypes':[{'CFBundleTypeName':f'erlu {label}','CFBundleTypeRole':'Editor','CFBundleTypeExtensions':['dfd']}] }))
else:
 dest=stage;dest.mkdir(parents=True);shutil.copy2(binary,dest/executable)
shutil.copytree(root/'assets/fonts',stage/'fonts')
for relative in ['LICENSE','NOTICE','README.md','docs/dfd.md','docs/ai.md','docs/schema/dfd-v1.schema.json','examples/order-fulfilment.dfd']:
 path=stage/relative;path.parent.mkdir(parents=True,exist_ok=True)
 shutil.copy2(root/relative,path)
if windows:
 shutil.copy2(root/'packaging/windows'/'dfd-file-association.reg.in',stage)
if windows or mac:shutil.make_archive(str(out/name),'zip',stage.parent,stage.name)
else:shutil.make_archive(str(out/name),'gztar',stage.parent,stage.name)
if a.appimage:
 appdir=out/f'{product}.AppDir'
 if appdir.exists():shutil.rmtree(appdir)
 bindir=appdir/'usr/bin';bindir.mkdir(parents=True)
 shutil.copy2(binary,bindir/product)
 licenses=appdir/'usr/share/licenses'/product;licenses.mkdir(parents=True)
 for notice in [root/'LICENSE',root/'NOTICE',*(root/'assets/fonts').glob('LICENSE-*.txt')]:
  shutil.copy2(notice,licenses/notice.name)
 desktop=appdir/f'{product}.desktop';shutil.copy2(root/'packaging/linux'/'erlu-dfd-editor.desktop',desktop)
 mime=appdir/'usr/share/mime/packages';mime.mkdir(parents=True)
 shutil.copy2(root/'packaging/linux'/'dfd.xml',mime/f'{product}.xml')
 shutil.copy2(root/'assets/icons/erlu.svg',appdir/f'{product}.svg')
 # linuxdeploy bundles native libraries; exclude GPU drivers, which belong to the host.
 subprocess.run(['linuxdeploy','--appdir',str(appdir),'--executable',str(bindir/product),'--desktop-file',str(desktop),'--icon-file',str(appdir/f'{product}.svg'),'--output','appimage'],check=True,cwd=out,env={**os.environ,'APPIMAGE_EXTRACT_AND_RUN':'1','LDAI_OUTPUT':f'{product}-{a.target}.AppImage'})
print(stage)
