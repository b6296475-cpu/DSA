#!/usr/bin/env bash
# Uji integrasi lengkap API Bli terhadap perilaku yang diharapkan index.html.
set -u

cd "$(cd "$(dirname "$0")" && pwd)"
if [ -d /home/z/my-project/work/rustup ]; then export RUSTUP_HOME=/home/z/my-project/work/rustup CARGO_HOME=/home/z/my-project/work/cargo PATH="/home/z/my-project/work/cargo/bin:$PATH"; fi
cargo build 2>/dev/null || { echo "BUILD GAGAL"; exit 1; }

PORT=39871
BASE="http://127.0.0.1:$PORT"
TESTDIR=$(mktemp -d /tmp/blitest.XXXXXX)
APPDIR="$TESTDIR/app"
MAINDIR="$TESTDIR/maindata"
mkdir -p "$APPDIR" "$MAINDIR"
export BLI_APP_DIR="$APPDIR"
export BLI_CONFIG="$TESTDIR/config.json"
export BLI_TEST_PICK_DIR="$MAINDIR"

./target/debug/Bli $PORT > "$TESTDIR/server.log" 2>&1 &
SRV=$!
sleep 1.2

TOKEN=$(rg -o 'token : ([0-9a-f]+)' -r '$1' "$TESTDIR/server.log" | head -1)
if [ -z "$TOKEN" ]; then echo "FATAL: server tidak jalan / token tidak ketemu"; cat "$TESTDIR/server.log"; kill $SRV; exit 1; fi

PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   - $1"; }
bad() { FAIL=$((FAIL+1)); echo "  GAGAL- $1"; }

jpost() { curl -s -X POST "$BASE/api/$1" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d "$2"; }
jcode() { curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/$1" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d "$2"; }

echo "== 1. Halaman utama =="
curl -s "$BASE/" -o "$TESTDIR/page.html"
if rg -q 'npb-version' "$TESTDIR/page.html" && [ $(stat -c%s "$TESTDIR/page.html") -gt 100000 ]; then ok "GET / menyajikan index.html lengkap"; else bad "GET /"; fi
if curl -s -o /dev/null -w '%{http_code}' "$BASE/" | rg -q '^200$'; then ok "status 200"; else bad "status halaman"; fi
CT=$(curl -s -o /dev/null -w '%{content_type}' "$BASE/")
if echo "$CT" | rg -q 'text/html'; then ok "content-type html ($CT)"; else bad "content-type: $CT"; fi

echo "== 2. ping & focus (tanpa token) =="
R=$(curl -s "$BASE/api/ping")
echo "$R" | rg -q 'bli-host' && ok "ping = $R" || bad "ping = $R"
R=$(curl -s -X POST "$BASE/api/focus")
[ "$R" = "{}" ] && ok "focus = $R" || bad "focus = $R"

echo "== 3. Proteksi token =="
C=$(jcode config '{}' -H "x: y")
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/config" -H "Content-Type: application/json" -d '{}')
[ "$C" = "401" ] && ok "tanpa token -> 401" || bad "tanpa token -> $C"

echo "== 4. config awal (belum ada folder) =="
R=$(jpost config '{}')
echo "$R" | rg -q '"folder":""' && echo "$R" | rg -q '"available":true' && ok "config kosong = $R" || bad "config awal = $R"

echo "== 5. pick src (folder aplikasi, tanpa dialog) =="
R=$(jpost pick '{"purpose":"src"}')
echo "$R" | rg -q '"cancel":false' && echo "$R" | rg -q '"root":"src"' && ok "pick src = $R" || bad "pick src = $R"

echo "== 6. pick main (dialog tersimulasi BLI_TEST_PICK_DIR) + config tersimpan =="
R=$(jpost pick '{"purpose":"main"}')
echo "$R" | rg -q '"cancel":false' && echo "$R" | rg -q '"root":"main"' && echo "$R" | rg -q '"name":"maindata"' && ok "pick main = $R" || bad "pick main = $R"
R=$(jpost config '{}')
echo "$R" | rg -q '"folder":"' && echo "$R" | rg -q '"name":"maindata"' && echo "$R" | rg -q '"available":true' && ok "config setelah pilih = $R" || bad "config setelah pilih = $R"
# config harus tersimpan ke file (permanen)
rg -q 'maindata' "$TESTDIR/config.json" && ok "config.json tersimpan di disk" || bad "config.json"

echo "== 7. fs: mkdir, touch, stat, write, read, list, remove =="
R=$(jpost fs/mkdir '{"root":"main","path":"Hasil_Proses"}')
[ "$R" = "{}" ] && ok "mkdir = $R" || bad "mkdir = $R"
R=$(jpost fs/touch '{"root":"main","path":"data/kosong.txt"}')
[ "$R" = "{}" ] && ok "touch (buat folder data sekaligus) = $R" || bad "touch = $R"
R=$(jpost fs/stat '{"root":"main","path":"Hasil_Proses"}')
echo "$R" | rg -q '"exists":true' && echo "$R" | rg -q '"kind":"directory"' && ok "stat folder = $R" || bad "stat folder = $R"
R=$(jpost fs/stat '{"root":"main","path":"tidak-ada.txt"}')
echo "$R" | rg -q '"exists":false' && ok "stat hilang = $R" || bad "stat hilang = $R"
# PUT fs/write dengan query param ter-encode (persis seperti jembatan NPB)
printf 'kolom1,kolom2\nA,1\nB,2\n' > "$TESTDIR/expected.csv"
curl -s -X PUT "$BASE/api/fs/write?root=main&path=Hasil_Proses%2Fhasil.csv" -H "X-NPB-Token: $TOKEN" --data-binary @"$TESTDIR/expected.csv" > /dev/null
R=$(jpost fs/read '{"root":"main","path":"Hasil_Proses/hasil.csv"}' -o "$TESTDIR/got.csv")
curl -s -X POST "$BASE/api/fs/read" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{"root":"main","path":"Hasil_Proses/hasil.csv"}' -D "$TESTDIR/hdr.txt" -o "$TESTDIR/got.csv"
if cmp -s "$TESTDIR/expected.csv" "$TESTDIR/got.csv"; then ok "fs/write + fs/read isi identik"; else bad "write/read mismatch"; fi
rg -qi 'x-mtime: [0-9]+' "$TESTDIR/hdr.txt" && ok "header X-Mtime ada" || bad "header X-Mtime"
R=$(jpost fs/list '{"root":"main","path":""}')
echo "$R" | rg -q '"Hasil_Proses"' && echo "$R" | rg -q '"data"' && echo "$R" | rg -q '"kind":"directory"' && ok "list root = $R" || bad "list root = $R"
R=$(jpost fs/list '{"root":"main","path":"Hasil_Proses"}')
echo "$R" | rg -q '"name":"hasil.csv"' && echo "$R" | rg -q '"kind":"file"' && ok "list sub = $R" || bad "list sub = $R"
# tulis file berspasi + unicode
curl -s -X PUT "$BASE/api/fs/write?root=main&path=data%2Flaporan%20penjualan%20desember.csv" -H "X-NPB-Token: $TOKEN" --data-binary 'tanggal,nilai' -o /dev/null
R=$(jpost fs/stat '{"root":"main","path":"data/laporan penjualan desember.csv"}')
echo "$R" | rg -q '"exists":true' && ok "nama file spasi+unicode" || bad "nama file spasi = $R"
# remove non-recursive folder berisi -> error InvalidModificationError
C=$(curl -s -o "$TESTDIR/r.json" -w '%{http_code}' -X POST "$BASE/api/fs/remove" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{"root":"main","path":"Hasil_Proses","recursive":false}')
rg -q 'InvalidModificationError' "$TESTDIR/r.json" && [ "$C" = "409" ] && ok "remove non-rekursif berisi -> $C" || bad "remove non-rekursif = $C $(cat $TESTDIR/r.json)"
R=$(jpost fs/remove '{"root":"main","path":"data/kosong.txt","recursive":false}')
[ "$R" = "{}" ] && ok "remove file = $R" || bad "remove file = $R"

echo "== 8. keamanan jalur (path traversal) =="
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/fs/read" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{"root":"main","path":"../../../etc/passwd"}')
[ "$C" = "403" ] && ok "traversal .. -> 403" || bad "traversal = $C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/fs/read" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{"root":"main","path":"C:\\Windows\\system32"}')
[ "$C" = "403" ] && ok "drive absolut -> 403" || bad "absolut = $C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/fs/list" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d '{"root":"hacker","path":""}')
[ "$C" = "404" ] && ok "root tak dikenal -> 404" || bad "root tak dikenal = $C"

echo "== 9. release (lupakan folder) =="
R=$(jpost release '{}')
[ "$R" = "{}" ] && ok "release = $R" || bad "release = $R"
R=$(jpost config '{}')
echo "$R" | rg -q '"folder":""' && ok "config kosong lagi = $R" || bad "config setelah release = $R"
# pilih lagi untuk uji update berikutnya
jpost pick '{"purpose":"main"}' > /dev/null

echo "== 10. log =="
R=$(jpost log '{"level":"warn","msg":"uji coba log"}')
[ "$R" = "{}" ] && ok "log = $R" || bad "log = $R"
rg -q 'uji coba log' "$APPDIR/error-log.txt" && ok "error-log.txt terisi" || bad "error-log.txt"

echo "== 11. versions (belum ada pembaruan) =="
R=$(jpost versions '{}')
echo "$R" | rg -q '"current":"v[0-9.]+"' && echo "$R" | rg -q '"builtin":"v[0-9.]+"' && echo "$R" | rg -q '"custom":false' && echo "$R" | rg -q '"updateDir"' && ok "versions = $(echo $R | head -c 120)..." || bad "versions = $R"
# v1.76: versi bawaan dicatat dinamis — uji tidak lagi terkunci angka versi
V0=$(echo "$R" | rg -o '"current":"[^"]*"' | head -1 | cut -d'"' -f4)
[ -n "$V0" ] && ok "versi bawaan aktif tercatat: $V0" || bad "versi bawaan tidak terbaca dari versions"

echo "== 12. update/apply: tidak ada file =="
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"none"' && ok "apply tanpa file = $R" || bad "apply tanpa file = $R"

echo "== 13. update/apply: pasang versi baru (.html) =="
mkdir -p "$APPDIR/update"
sed -E 's/(npb-version" content=")v[0-9]+\.[0-9]+/\1v1.99/' assets/index.html > "$APPDIR/update/pembaruan-v1.99.html"
sleep 1.1
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"installed"' && echo "$R" | rg -q "\"oldVersion\":\"$V0\"" && echo "$R" | rg -q '"newVersion":"v1.99"' && ok "apply terpasang = $R" || bad "apply = $R"
[ -f "$APPDIR/index.html" ] && rg -q 'v1.99' "$APPDIR/index.html" && ok "index.html baru aktif" || bad "index.html baru"
ls "$APPDIR/backup" | rg -q '^app-' && ok "cadangan app- dibuat" || bad "cadangan app-"
ls "$APPDIR/backup" | rg -q '^update-terpasang-' && ok "paket update-terpasang- disalin" || bad "paket terpasang"
[ ! -f "$APPDIR/update/pembaruan-v1.99.html" ] && ok "file pembaruan dikonsumsi" || bad "file pembaruan masih ada"
curl -s "$BASE/" | rg -q 'v1.99' && ok "halaman tersaji versi baru" || bad "halaman masih versi lama"
R=$(jpost versions '{}')
echo "$R" | rg -q '"current":"v1.99"' && echo "$R" | rg -q '"custom":true' && echo "$R" | rg -q "\"version\":\"$V0\"" && ok "versions setelah pasang (cadangan lama = $V0)" || bad "versions setelah pasang = $R"

echo "== 14. update/apply: versi sama ditolak =="
sed -E 's/(npb-version" content=")v[0-9]+\.[0-9]+/\1v1.99/' assets/index.html > "$APPDIR/update/duplikat.html"
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"rejected"' && echo "$R" | rg -q 'versi sama' && ok "versi sama ditolak = $R" || bad "versi sama = $R"
[ -f "$APPDIR/update/ditolak/duplikat.html" ] && ok "file ditolak dipindah ke update/ditolak" || bad "file ditolak hilang"

echo "== 15. rollback ke bawaan =="
R=$(jpost rollback '{"name":"__bawaan__"}')
[ "$R" = "{}" ] && ok "rollback bawaan = $R" || bad "rollback bawaan = $R"
R=$(jpost versions '{}')
echo "$R" | rg -q "\"current\":\"$V0\"" && echo "$R" | rg -q '"custom":false' && ok "kembali ke versi bawaan ($V0)" || bad "versions setelah rollback = $R"

echo "== 16. rollback ke cadangan bernama =="
NAME=$(ls "$APPDIR/backup" | rg '^app-' | tail -1)
R=$(jpost rollback "{\"name\":\"$NAME\"}")
[ "$R" = "{}" ] && ok "rollback $NAME = $R" || bad "rollback $NAME = $R"
curl -s "$BASE/" | rg -q 'v1.99' && ok "versi cadangan aktif lagi" || bad "versi cadangan tidak aktif"
C=$(jpost rollback '{"name":"..\/jahat"}' > /dev/null; curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/rollback" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" -d "{\"name\":\"../jahat\"}")
[ "$C" = "400" ] && ok "nama cadangan jahat -> 400" || bad "nama jahat = $C"

echo "== 17. restart (mode uji: hanya dicatat) =="
R=$(jpost restart '{}')
[ "$R" = "{}" ] && ok "restart = $R" || bad "restart = $R"
rg -q 'restart' "$APPDIR/error-log.txt" && ok "restart tercatat di log" || bad "log restart"

echo "== 18. pemangkasan cadangan (install baru memicu prune -> 3 terbaru) =="
for i in 1 2 3 4 5 6 7 8 9 10 11; do
  D="$APPDIR/backup/app-2000010$(printf '%02d' $i)-000000-cadangan$i"
  mkdir -p "$D"; cp "$APPDIR/index.html" "$D/index.html"
  printf '{"version":"v0.%d","time":"uji %d"}' $i $i > "$D/meta.json"
done
SEBELUM=$(ls "$APPDIR/backup" | rg -c '^app-' || true)
sed -E 's/(npb-version" content=")v[0-9]+\.[0-9]+/\1v2.00/' assets/index.html > "$APPDIR/update/pembaruan-v2.00.html"
R=$(jpost update/apply '{}')
echo "$R" | rg -q '"status":"installed"' && echo "$R" | rg -q '"newVersion":"v2.00"' && ok "pembaruan v2.00 terpasang" || bad "apply v2.00 = $R"
SESUDAH=$(ls "$APPDIR/backup" | rg -c '^app-' || true)
if [ "$SESUDAH" = "3" ]; then ok "cadangan dipangkas $SEBELUM -> $SESUDAH (3 terbaru, v1.75+)"; else bad "cadangan: $SEBELUM -> $SESUDAH (harus 3)"; fi
R=$(jpost versions '{}')
echo "$R" | rg -q '"current":"v2.00"' && ok "versi terakhir aktif" || bad "versi terakhir = $R"

echo "== 19. convert/line00 (mesin native v1.77) =="
# payload dibangun via file agar escape JSON aman
python3 - "$TESTDIR/conv.json" <<'PYEOF'
import json, sys
payload = {
  "minor": {"name": "Minor.csv", "text": "PLU,PLANOGRAM,TYPE_RAK,FRACTION,MINOR_TOKO\n0001,A-01,TDKPICK,1,3\n0002,B-02,NONRAK,2,5\n"},
  "lpp": {"name": "Lpp.csv", "text": "PLU,DESC2,PTAG,QTY_LPP\n0001,Indomie Goreng,Y,10\n0002,Chitato,Y,0\n"},
  "hrgbeli": {"name": "hrgbeli.csv", "text": "PRDCD,KDSB,FRAC\n0001,SB-01,1\n0002,SB-02,2\n"},
  "pluline00Text": None, "ketpluText": "PLU,KETERANGAN\n0001,PROMO\n",
  "tanggal": "05/12/2026", "folderName": "maindata"
}
open(sys.argv[1], "w").write(json.dumps(payload))
PYEOF
# folderName salah -> fallback ke mesin JS
python3 -c "import json,sys; d=json.load(open('$TESTDIR/conv.json')); d['folderName']='folder-lain'; json.dump(d, open('$TESTDIR/conv-lain.json','w'))"
R=$(jpost convert/line00 "$(cat "$TESTDIR/conv-lain.json")")
echo "$R" | rg -q '"fallback":true' && ok "folder beda -> fallback = $R" || bad "fallback folder beda = $R"
# proses normal
C=$(curl -s -o "$TESTDIR/conv-resp.json" -w '%{http_code}' -X POST "$BASE/api/convert/line00" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/conv.json")
[ "$C" = "200" ] && ok "convert status 200" || bad "convert status = $C"
rg -q '"ok":true' "$TESTDIR/conv-resp.json" && ok "convert ok:true" || bad "convert ok"
rg -q '"baris_akhir":1' "$TESTDIR/conv-resp.json" && ok "baris_akhir = 1 (filter TDKPICK)" || bad "baris_akhir"
rg -q '"prddd_filename":"prd05.csv"' "$TESTDIR/conv-resp.json" && rg -q '"prddd_folder_name":"2612"' "$TESTDIR/conv-resp.json" && ok "prddd05.csv di folder 2612" || bad "nama file prddd"
rg -q '"ket_cocok":1' "$TESTDIR/conv-resp.json" && ok "ketplu cocok 1" || bad "ket_cocok"
# file benar-benar tertulis di folder data dengan BOM UTF-8 + CRLF
if [ "$(head -c 3 "$MAINDIR/update/prodmast.csv" | od -An -tx1 | tr -d ' \n')" = "efbbbf" ]; then ok "prodmast.csv ber-BOM UTF-8"; else bad "BOM prodmast"; fi
rg -q '0001,Indomie Goreng,A-01,TDKPICK,SB-01,Y,10' "$MAINDIR/update/prodmast.csv" && ok "isi prodmast benar" || bad "isi prodmast"
rg -q '0001,Indomie Goreng,A-01,TDKPICK,SB-01,Y,10,PROMO' "$MAINDIR/output/line00.csv" && ok "line00.csv berkolom keterangan" || bad "isi line00"
[ -f "$MAINDIR/output/2612/prd05.csv" ] && ok "copy folder YYMM ada" || bad "copy YYMM"
# validasi: Lpp kosong -> 400 dengan pesan persis mesin JS
python3 -c "import json; d=json.load(open('$TESTDIR/conv.json')); d['lpp']['text']='PLU,DESC2\n'; json.dump(d, open('$TESTDIR/conv-kosong.json','w'))"
C=$(curl -s -o "$TESTDIR/conv-err.json" -w '%{http_code}' -X POST "$BASE/api/convert/line00" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/conv-kosong.json")
[ "$C" = "400" ] && ok "Lpp kosong -> 400" || bad "status Lpp kosong = $C"
rg -q '"error":"Lpp.csv kosong."' "$TESTDIR/conv-err.json" && ok "pesan error persis mesin JS" || bad "pesan error"
# tanggal tidak valid -> 400
python3 -c "import json; d=json.load(open('$TESTDIR/conv.json')); d['tanggal']='99/99/9999'; json.dump(d, open('$TESTDIR/conv-tgl.json','w'))"
C=$(jcode convert/line00 "$(cat "$TESTDIR/conv-tgl.json")")
[ "$C" = "400" ] && ok "tanggal tidak valid -> 400" || bad "tanggal tidak valid = $C"

echo "== 19b. convert/perubahan (mesin native v1.80) =="
# prdDD: prd05.csv sudah dibuat tes line00 (folder 2612); buat prd04 (H-1) dgn
# frac sama, lalu ubah frac 0002 di prd05 (2 -> 5) agar terhitung perubahan
cp "$MAINDIR/output/2612/prd05.csv" "$MAINDIR/output/2612/prd04.csv"
python3 - "$MAINDIR/output/2612/prd05.csv" <<'PYEOF'
import sys
p = sys.argv[1]
t = open(p, encoding="utf-8").read()
t = t.replace("0002,Chitato,B-02,NONRAK,SB-02,Y,2,5,0", "0002,Chitato,B-02,NONRAK,SB-02,Y,5,5,0")
open(p, "w", encoding="utf-8", newline="").write(t)
PYEOF
# folderName salah -> fallback
python3 -c "import json; open('$TESTDIR/per-lain.json','w').write(json.dumps({'modKey':'frac','tanggal':'05/12/2026','folderName':'folder-lain'}))"
R=$(jpost convert/perubahan "$(cat "$TESTDIR/per-lain.json")")
echo "$R" | rg -q '"fallback":true' && ok "perubahan folder beda -> fallback" || bad "perubahan fallback = $R"
# proses frac normal
python3 -c "import json; open('$TESTDIR/per.json','w').write(json.dumps({'modKey':'frac','tanggal':'05/12/2026','folderName':'maindata','folderMode':'auto','minorText':'plu,deskripsi\n0002,Chitato Unggul\n','minorName':'Minor.csv','sumberDesc':{},'sumberQty':{},'sumberLoaded':False}))"
C=$(curl -s -o "$TESTDIR/per-resp.json" -w '%{http_code}' -X POST "$BASE/api/convert/perubahan" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/per.json")
[ "$C" = "200" ] && ok "perubahan status 200" || bad "perubahan status = $C"
rg -q '"ok":true' "$TESTDIR/per-resp.json" && ok "perubahan ok:true" || bad "perubahan ok"
rg -q '"final_count":1' "$TESTDIR/per-resp.json" && ok "perubahan final_count=1 (0002)" || bad "final_count"
rg -q '"plu_count":2' "$TESTDIR/per-resp.json" && ok "plu_count=2" || bad "plu_count"
rg -q '"h_col":"frac05"' "$TESTDIR/per-resp.json" && ok "h_col frac05" || bad "h_col"
rg -q 'Perubahan Frac\.csv' "$TESTDIR/per-resp.json" && ok "hasil_path ada" || bad "hasil_path"
# file tertulis: tabel ber-BOM, hasil ber-BOM, xlsx ZIP (PK)
if [ "$(head -c 3 "$MAINDIR/data/frac.csv" | od -An -tx1 | tr -d ' \n')" = "efbbbf" ]; then ok "frac.csv ber-BOM"; else bad "BOM frac.csv"; fi
# diskripsi dari fallback Minor.csv (quirk asli: kandidat DESKRIPSI(E) tak
# pernah cocok dgn header diskripsi(I) — perilaku identik dgn mesin JS)
rg -q '0002,Chitato Unggul,B-02,NONRAK,0,2,5,Perubahan Frac' "$MAINDIR/output/Perubahan Frac.csv" && ok "isi Perubahan Frac.csv benar" || bad "isi Perubahan Frac.csv"
if [ "$(head -c 2 "$MAINDIR/output/History_Frac.xlsx" | od -An -tx1 | tr -d ' \n')" = "504b" ]; then ok "History_Frac.xlsx ZIP (PK)"; else bad "xlsx PK"; fi
# minor: tidak ada perubahan -> final_count 0
python3 -c "import json; d=json.load(open('$TESTDIR/per.json')); d['modKey']='minor'; json.dump(d, open('$TESTDIR/per-minor.json','w'))"
C=$(jcode convert/perubahan "$(cat "$TESTDIR/per-minor.json")")
[ "$C" = "200" ] && ok "perubahan minor status 200" || bad "minor status = $C"
R=$(jpost convert/perubahan "$(cat "$TESTDIR/per-minor.json")")
echo "$R" | rg -q '"final_count":0' && ok "minor tanpa perubahan -> final_count=0" || bad "minor final_count"
# tanggal tidak valid -> 400
python3 -c "import json; d=json.load(open('$TESTDIR/per.json')); d['tanggal']='99/99/9999'; json.dump(d, open('$TESTDIR/per-tgl.json','w'))"
C=$(jcode convert/perubahan "$(cat "$TESTDIR/per-tgl.json")")
[ "$C" = "400" ] && ok "perubahan tanggal tidak valid -> 400" || bad "perubahan tanggal = $C"

echo "== 20. kkso/process (mesin native v1.78) =="
# payload dari golden-vector (mesin JS asli) — konsistensi endpoint vs golden
python3 - "$TESTDIR/kkso.json" <<'PYEOF'
import json, sys
sc = [s for s in json.load(open("tests/fixtures/golden-kkso.json")) if s["name"] == "normal-lengkap"][0]
json.dump(sc["inp"], open(sys.argv[1], "w"))
PYEOF
C=$(curl -s -o "$TESTDIR/kkso-resp.json" -w '%{http_code}' -X POST "$BASE/api/kkso/process" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/kkso.json")
[ "$C" = "200" ] && ok "kkso status 200" || bad "kkso status = $C"
rg -q '"dateKey":"51113"' "$TESTDIR/kkso-resp.json" && ok "kkso dateKey 51113" || bad "kkso dateKey"
rg -q '"LINE00"' "$TESTDIR/kkso-resp.json" && rg -q '"LINEVIRTUAL"' "$TESTDIR/kkso-resp.json" && rg -q '"RESUME_VIR"' "$TESTDIR/kkso-resp.json" && ok "kkso 3 laporan ada" || bad "kkso laporan"
rg -q 'SELESAI: 3 laporan dihasilkan' "$TESTDIR/kkso-resp.json" && ok "kkso log SELESAI" || bad "kkso log"
rg -q '"nklPlu":3' "$TESTDIR/kkso-resp.json" && ok "kkso stats nklPlu = 3" || bad "kkso stats"
# MASTERDC DBF lewat base64 — skenario golden kedua
python3 - "$TESTDIR/kkso-dbf.json" <<'PYEOF'
import json, sys
sc = [s for s in json.load(open("tests/fixtures/golden-kkso.json")) if s["name"] == "masterdc-dbf"][0]
json.dump(sc["inp"], open(sys.argv[1], "w"))
PYEOF
C=$(curl -s -o "$TESTDIR/kkso-dbf-resp.json" -w '%{http_code}' -X POST "$BASE/api/kkso/process" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/kkso-dbf.json")
[ "$C" = "200" ] && ok "kkso masterdc DBF -> 200" || bad "kkso dbf = $C"
rg -q '"masterdcRows":9' "$TESTDIR/kkso-dbf-resp.json" && ok "kkso DBF terbaca (9 baris)" || bad "kkso dbf rows"
# tanggal tidak valid -> 400 dengan pesan persis mesin JS
python3 -c "import json; d=json.load(open('$TESTDIR/kkso.json')); d['tanggal']='13/13/2025'; json.dump(d, open('$TESTDIR/kkso-err.json','w'))"
C=$(jcode kkso/process "$(cat "$TESTDIR/kkso-err.json")")
[ "$C" = "400" ] && ok "kkso tanggal invalid -> 400" || bad "kkso tgl invalid = $C"
# mstx bulan beda -> 400 pesan HARAP UPDATE (persis kkso.prg)
python3 -c "import json; d=json.load(open('$TESTDIR/kkso.json')); d['mstx']=[{'name':'MSTXHG12AA.CSV','text':d['mstx'][0]['text'],'lastModified':None}]; json.dump(d, open('$TESTDIR/kkso-err2.json','w'))"
C=$(jcode kkso/process "$(cat "$TESTDIR/kkso-err2.json")")
[ "$C" = "400" ] && ok "kkso bulan mstx beda -> 400" || bad "kkso mstx = $C"
jpost kkso/process "$(cat "$TESTDIR/kkso-err2.json")" | rg -q 'HARAP UPDATE MSTXHG.CSV SESUAI TGL' && ok "pesan HARAP UPDATE persis" || bad "pesan mstx"

echo "== 21. dpddup/process (mesin native v1.78) =="
python3 - "$TESTDIR/dd.json" <<'PYEOF'
import json, sys
sc = [s for s in json.load(open("tests/fixtures/golden-dpddup.json")) if s["name"] == "normal-lengkap"][0]
json.dump({"name": sc["fileName"], "text": sc["text"]}, open(sys.argv[1], "w"))
PYEOF
C=$(curl -s -o "$TESTDIR/dd-resp.json" -w '%{http_code}' -X POST "$BASE/api/dpddup/process" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/dd.json")
[ "$C" = "200" ] && ok "dpddup status 200" || bad "dpddup status = $C"
rg -q '"dupIds":3' "$TESTDIR/dd-resp.json" && rg -q '"skip00":1' "$TESTDIR/dd-resp.json" && ok "dpddup stats double (3 ID) & skip00" || bad "dpddup stats"
rg -q '"TUKAR"' "$TESTDIR/dd-resp.json" && rg -q '"PUTAR"' "$TESTDIR/dd-resp.json" && rg -q '"PERIKSA"' "$TESTDIR/dd-resp.json" && ok "dpddup saran roling lengkap" || bad "dpddup roling"
rg -q '"GESER ID"' "$TESTDIR/dd-resp.json" && ok "dpddup status GESER ID" || bad "dpddup geser"
# kolom wajib hilang -> 400
python3 -c "import json; json.dump({'name':'x.csv','text':'LINE,RAK,PLU\n01,1,100\n'}, open('$TESTDIR/dd-err.json','w'))"
C=$(jcode dpddup/process "$(cat "$TESTDIR/dd-err.json")")
[ "$C" = "400" ] && ok "dpddup tanpa ID_DPD -> 400" || bad "dpddup kolom = $C"
jpost dpddup/process "$(cat "$TESTDIR/dd-err.json")" | rg -q 'Kolom wajib tidak ditemukan' && ok "pesan kolom wajib persis" || bad "pesan kolom"

echo "== 22. expdate/process (mesin native v1.78) =="
python3 - "$TESTDIR/exp.json" <<'PYEOF'
import json, sys
sc = [s for s in json.load(open("tests/fixtures/golden-expdate.json")) if s["name"] == "normal-lengkap"][0]
json.dump(sc["inp"], open(sys.argv[1], "w"))
PYEOF
C=$(curl -s -o "$TESTDIR/exp-resp.json" -w '%{http_code}' -X POST "$BASE/api/expdate/process" -H "X-NPB-Token: $TOKEN" -H "Content-Type: application/json" --data-binary @"$TESTDIR/exp.json")
[ "$C" = "200" ] && ok "expdate status 200" || bad "expdate status = $C"
rg -q '"EXPSTORAGE"' "$TESTDIR/exp-resp.json" && rg -q '"FOKUS_TDKFIFO"' "$TESTDIR/exp-resp.json" && ok "expdate 8 laporan (spot)" || bad "expdate laporan"
rg -q '"st":7' "$TESTDIR/exp-resp.json" && ok "expdate stats st = 7" || bad "expdate stats"
rg -q '"tdkFifo":3' "$TESTDIR/exp-resp.json" && ok "expdate tdkFifo = 3" || bad "expdate fifo"
# tanggal kalender tidak valid -> 400 pesan persis
python3 -c "import json; d=json.load(open('$TESTDIR/exp.json')); d['tanggal']='31/02/2025'; json.dump(d, open('$TESTDIR/exp-err.json','w'))"
C=$(jcode expdate/process "$(cat "$TESTDIR/exp-err.json")")
[ "$C" = "400" ] && ok "expdate tanggal invalid -> 400" || bad "expdate tgl = $C"
jpost expdate/process "$(cat "$TESTDIR/exp-err.json")" | rg -q 'Tanggal acuan harus DD/MM/YYYY yang valid' && ok "pesan tanggal acuan persis" || bad "pesan tgl"

echo
echo "HASIL: $PASS lulus, $FAIL gagal"
kill $SRV 2>/dev/null
rm -rf "$TESTDIR"
[ $FAIL -eq 0 ] && exit 0 || exit 1
