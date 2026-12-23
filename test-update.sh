#!/usr/bin/env bash
# Uji alur PEMBARUAN MENYELURUH Bli:
#   index.html + semua file pendukung (aset, data) + penggantian host exe,
#   lengkap dengan penyajian statis, manifest, rollback, dan transaksi aman.
set -u

cd "$(cd "$(dirname "$0")" && pwd)"
if [ -d /home/z/my-project/work/rustup ]; then export RUSTUP_HOME=/home/z/my-project/work/rustup CARGO_HOME=/home/z/my-project/work/cargo PATH="/home/z/my-project/work/cargo/bin:$PATH"; fi
cargo build 2>/dev/null || { echo "BUILD GAGAL"; exit 1; }

PORT=39877
BASE="http://127.0.0.1:$PORT"
TESTDIR=$(mktemp -d /tmp/bliupd.XXXXXX)
APPDIR="$TESTDIR/app"
mkdir -p "$APPDIR"
export BLI_APP_DIR="$APPDIR"
export BLI_CONFIG="$TESTDIR/config.json"

EXE="$(pwd)/target/debug/Bli"
EXE_SUM_SEBELUM=$(sha256sum "$EXE" | cut -d' ' -f1)

"$EXE" $PORT > "$TESTDIR/server.log" 2>&1 &
SRV=$!
sleep 1.2
TOKEN=$(rg -o 'token : ([0-9a-f]+)' -r '$1' "$TESTDIR/server.log" | head -1)
if [ -z "$TOKEN" ]; then echo "FATAL: server tidak jalan"; cat "$TESTDIR/server.log"; kill $SRV; exit 1; fi

# v1.76: versi bawaan exe dicatat dinamis (uji tidak lagi terkunci v1.71)
V0=""
for i in 1 2 3 4 5; do
  V0=$(curl -s -X POST "$BASE/api/versions" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{}' | rg -o '"builtin":"[^"]*"' | head -1 | cut -d'"' -f4)
  [ -n "$V0" ] && break
  sleep 0.5
done
[ -n "$V0" ] || { echo "FATAL: versi bawaan tidak terbaca"; kill $SRV; exit 1; }
echo "versi bawaan exe: $V0"

PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   - $1"; }
bad() { FAIL=$((FAIL+1)); echo "  GAGAL- $1"; }
jpost() { curl -s -X POST "$BASE/api/$1" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d "$2"; }

html_v() { printf '<!DOCTYPE html><html><head><meta name="npb-version" content="%s"></head><body>UJI %s</body></html>' "$1" "$1"; }

echo "== A. paket ZIP menyeluruh: index.html + aset + file data =="
UPD="$APPDIR/update"; mkdir -p "$UPD"
Z1="$TESTDIR/paket-v2.50.zip"; mkdir -p "$TESTDIR/paket-v2.50/aset" "$TESTDIR/paket-v2.50/data"
html_v v2.50 > "$TESTDIR/paket-v2.50/index.html"
echo 'console.log("aset baru v2.50");' > "$TESTDIR/paket-v2.50/aset/app.js"
echo 'berkas fs pendukung v2.50' > "$TESTDIR/paket-v2.50/data/info.txt"
echo sampah > "$TESTDIR/paket-v2.50/.DS_Store"
(cd "$TESTDIR" && zip -qr paket-v2.50.zip paket-v2.50 -x '*/.DS_Store' && zip -q paket-v2.50.zip "paket-v2.50/__MACOSX/x") 2>/dev/null
cp "$Z1" "$UPD/"
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"installed"' && echo "$R" | rg -q '"newVersion":"v2.50"' && ok "paket v2.50 terpasang ($R)" || bad "paket v2.50: $R"
[ -f "$APPDIR/index.html" ] && ok "index.html custom terpasang" || bad "index.html custom tidak ada"
[ -f "$APPDIR/aset/app.js" ] && ok "aset/app.js terpasang" || bad "aset/app.js tidak terpasang"
[ -f "$APPDIR/data/info.txt" ] && ok "data/info.txt (file pendukung) terpasang" || bad "data/info.txt tidak terpasang"
[ -f "$APPDIR/installed-files.json" ] && ok "manifest installed-files.json ada" || bad "manifest tidak ada"

echo "== B. penyajian statis file hasil pembaruan =="
S=$(curl -s "$BASE/aset/app.js")
[ "$S" = 'console.log("aset baru v2.50");' ] && ok "GET /aset/app.js tersaji benar" || bad "GET /aset/app.js: $S"
CT=$(curl -s -o /dev/null -w '%{content_type}' "$BASE/aset/app.js")
echo "$CT" | rg -q 'javascript' && ok "content-type js ($CT)" || bad "content-type: $CT"
S2=$(curl -s "$BASE/data/info.txt")
[ "$S2" = 'berkas fs pendukung v2.50' ] && ok "GET /data/info.txt tersaji" || bad "GET /data/info.txt: $S2"
C404=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/tidak-ada.png")
[ "$C404" = "404" ] && ok "file tak ada -> 404" || bad "404 salah: $C404"
SPA=$(curl -s "$BASE/rute/tanpa-ekstensi")
echo "$SPA" | rg -q 'v2.50' && ok "fallback SPA (rute tanpa ekstensi) -> halaman utama" || bad "fallback SPA gagal"

echo "== C. berkas sistem host tidak disajikan =="
for P in "/installed-files.json" "/error-log.txt" "/Bli.exe" "/update/paket.zip"; do
  C=$(curl -s -o /dev/null -w '%{http_code}' "$BASE$P")
  [ "$C" = "404" ] && ok "$P -> 404 (terlindungi)" || bad "$P -> $C (harusnya 404)"
done

echo "== D. penggantian host exe lewat paket (menyeluruh sampai host) =="
sleep 1.1  # pastikan stempel waktu cadangan berbeda
Z2="$TESTDIR/ganti-host.zip"; mkdir -p "$TESTDIR/gh"
html_v v2.60 > "$TESTDIR/gh/index.html"
{ printf 'MZ'; head -c 300 /dev/zero | tr '\0' 'X'; } > "$TESTDIR/gh/Bli"
(cd "$TESTDIR/gh" && zip -qr ../ganti-host.zip .)
cp "$Z2" "$UPD/"
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"installed"' && echo "$R" | rg -q '"exeUpdated":true' && ok "paket v2.60 + exe terpasang ($R)" || bad "ganti exe: $R"
MAGIC=$(head -c 2 "$EXE")
[ "$MAGIC" = "MZ" ] && ok "host exe di tempat asli TERGANTI (MZ)" || bad "exe tidak terganti: $MAGIC"
V=$(jpost versions '{}' | rg -o '"current":"[^"]*"' | head -1)
echo "$V" | rg -q 'v2.60' && ok "versi aktif v2.60" || bad "versi: $V"

echo "== E. exe palsu (bukan MZ) ditolak =="
sleep 1.1
Z3="$TESTDIR/busuk.zip"; mkdir -p "$TESTDIR/bs"
html_v v2.70 > "$TESTDIR/bs/index.html"
echo "ini bukan exe sama sekali" > "$TESTDIR/bs/Bli"
(cd "$TESTDIR/bs" && zip -qr ../busuk.zip .)
cp "$Z3" "$UPD/"
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"rejected"' && echo "$R" | rg -q 'MZ' && ok "exe palsu ditolak ($R)" || bad "exe palsu: $R"
V=$(jpost versions '{}' | rg -o '"current":"[^"]*"' | head -1)
echo "$V" | rg -q 'v2.60' && ok "versi tetap v2.60 (ditolak tidak mengubah)" || bad "versi berubah: $V"

echo "== F. rollback menyeluruh: pulihkan SEMUA file + exe =="
# cadangan TERBARU = kondisi v2.50 (sebelum pemasangan ganti-host)
NAMA=$(jpost versions '{}' | rg -o '"name":"app-[^"]*"' | head -1 | cut -d'"' -f4)
R=$(jpost rollback "{\"name\":\"$NAMA\"}")
[ "$R" = "{}" ] && ok "rollback ke $NAMA" || bad "rollback: $R"
V=$(jpost versions '{}' | rg -o '"current":"[^"]*"' | head -1)
echo "$V" | rg -q 'v2.50' && ok "versi kembali v2.50" || bad "versi setelah rollback: $V"
[ -f "$APPDIR/aset/app.js" ] && ok "aset/app.js dipulihkan" || bad "aset hilang setelah rollback"
[ -f "$APPDIR/data/info.txt" ] && ok "data/info.txt dipulihkan" || bad "data hilang setelah rollback"
EXE_SUM_SESUDAH=$(sha256sum "$EXE" | cut -d' ' -f1)
[ "$EXE_SUM_SESUDAH" = "$EXE_SUM_SEBELUM" ] && ok "host exe ASLI dipulihkan (hash sama)" || bad "exe belum kembali ke asli"

echo "== G. rollback ke bawaan exe: semua file pembaruan dibersihkan =="
R=$(jpost rollback '{"name":"__bawaan__"}')
[ "$R" = "{}" ] && ok "rollback bawaan" || bad "rollback bawaan: $R"
[ ! -f "$APPDIR/index.html" ] && ok "index.html custom dihapus" || bad "index.html masih ada"
[ ! -f "$APPDIR/aset/app.js" ] && ok "aset dibersihkan" || bad "aset masih ada"
[ ! -f "$APPDIR/installed-files.json" ] && ok "manifest dibersihkan" || bad "manifest masih ada"
V=$(jpost versions '{}' | rg -o '"current":"[^"]*"' | head -1)
[ "$V" = "\"current\":\"$V0\"" ] && ok "versi bawaan $V0 aktif" || bad "versi: $V (harusnya bawaan $V0)"
curl -s "$BASE/" | rg -q 'npb-version' && ok "halaman bawaan tersaji" || bad "halaman bawaan gagal"

kill $SRV 2>/dev/null; wait $SRV 2>/dev/null
echo
echo "HASIL: $PASS lulus, $FAIL gagal"
[ "$FAIL" -eq 0 ] || exit 1
