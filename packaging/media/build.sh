#!/usr/bin/env bash
# Run from the repository root or extracted corresponding-source bundle.
set -eo pipefail
target=$1
recipe=$(cd "$(dirname "$0")" && pwd)
base="$PWD/target/media-$target"
src="$base/src"
prefix="$base/prefix"
out="$base/tools"
dist="$base/download"
mkdir -p "$src" "$prefix" "$out/licenses" "$dist" "$base/done"
jobs=$(getconf _NPROCESSORS_ONLN || echo 3)
export PATH="$prefix/bin:$PATH" PKG_CONFIG_PATH="$prefix/lib/pkgconfig"
export CMAKE_POLICY_VERSION_MINIMUM=3.5
cm=(-G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON)
ff=(--enable-gpl --enable-version3 --disable-nonfree --disable-network --disable-autodetect
    --disable-debug --disable-doc --disable-ffplay --disable-shared --enable-static
    --enable-libx264 --enable-libx265 --enable-libvpx --enable-libopus --enable-libmp3lame
    --enable-libdav1d --enable-zlib --pkg-config-flags=--static)
host=()
meson_args=()
xflags=()
libs=-lstdc++
cross=""
components="zlib opus lame dav1d vpx x264 x265"
case "$target" in
    macos-*)
        libs=-lc++
        ff+=(--enable-videotoolbox --enable-audiotoolbox)
        # Apple's bundled assembler needs a matching libvpx Darwin target.
        vpx_target="$(uname -m)-darwin24-gcc"
        export CC=clang CXX=clang++
        ;;
    linux-*)
        components="$components nvcodec"
        ff+=(--enable-vaapi --enable-libdrm)
        if [[ "$target" == linux-x64 ]]; then
            components="$components vpl"
            ff+=(--enable-libvpl)
            vpx_target=x86_64-linux-gcc
        else
            vpx_target=arm64-linux-gcc
        fi
        ;;
    windows-x64)
        components="$components nvcodec amf vpl"
        cross=x86_64-w64-mingw32-
        export CC=${cross}gcc CXX=${cross}g++ AR=${cross}ar RANLIB=${cross}ranlib
        export PKG_CONFIG_LIBDIR="$PKG_CONFIG_PATH"
        cm+=(-DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 -DCMAKE_C_COMPILER="$CC" -DCMAKE_CXX_COMPILER="$CXX" -DCMAKE_RC_COMPILER="${cross}windres")
        host=(--host=x86_64-w64-mingw32)
        xflags=(--cross-prefix="$cross")
        ff+=(--arch=x86_64 --target-os=mingw32 --enable-cross-compile --cross-prefix="$cross" --pkg-config=pkg-config
             --enable-amf --disable-filter=amf_capture --enable-libvpl --enable-d3d11va --enable-dxva2 "--extra-ldflags=-static -static-libgcc -static-libstdc++")
        vpx_target=x86_64-win64-gcc
        meson_args=(--cross-file "$recipe/mingw.ini")
        ;;
    *) exit 2 ;;
esac
if [[ "$target" != macos-* ]]; then
    ff+=(--enable-ffnvcodec --enable-cuvid --enable-nvdec --enable-nvenc)
fi

build_component() (
    set -e
    n=$1
    echo "== $target $n =="
    read -r name hash url < <(grep "^$n " "$recipe/sources.lock")
    file="$dist/$n.tar"
    if [[ ! -f "$file" ]] || ! (echo "$hash  $file" | shasum -a 256 -c -); then
        if [[ -f "$recipe/archives/$n.tar" ]]; then
            cp "$recipe/archives/$n.tar" "$file"
        else
            if [[ "$n" == zlib ]]; then url=https://github.com/madler/zlib/releases/download/v1.3.1/zlib-1.3.1.tar.gz; fi
            curl --retry 4 -fsSL "$url" -o "$file.partial"
            echo "$hash  $file.partial" | shasum -a 256 -c - || { shasum -a 256 "$file.partial"; exit 1; }
            mv "$file.partial" "$file"
        fi
    fi
    echo "$hash  $file" | shasum -a 256 -c -
    if [[ -f "$base/done/$n" ]]; then exit 0; fi
    dir=$(mktemp -d "$src/$n.XXXXXX")
    cd "$dir"
    tar -xf "$file" --strip-components=1
    mkdir -p "$out/licenses/$n"
    for f in COPYING* LICEN?E* LICENSE* PATENTS* NOTICE* AUTHORS*; do
        if [[ -f "$f" ]]; then cp "$f" "$out/licenses/$n/"; fi
    done
    case "$n" in
        zlib)
            if [[ "$target" == windows-* ]]; then
                make -f win32/Makefile.gcc -j"$jobs" PREFIX="$cross" libz.a
                mkdir -p "$prefix/include" "$prefix/lib"
                cp libz.a "$prefix/lib/"
                cp zlib.h zconf.h "$prefix/include/"
            else
                ./configure --prefix="$prefix" --static
                make -j"$jobs"
                make install
            fi ;;
        opus)
            cmake -S . -B build "${cm[@]}" -DOPUS_BUILD_PROGRAMS=OFF -DOPUS_BUILD_TESTING=OFF
            cmake --build build -j "$jobs"
            cmake --install build ;;
        lame)
            ./configure "${host[@]}" --prefix="$prefix" --disable-shared --enable-static --disable-frontend --disable-decoder --disable-gtktest
            make -j"$jobs"
            make install ;;
        dav1d)
            meson setup build "${meson_args[@]}" --prefix "$prefix" --libdir lib --default-library static --buildtype release -Denable_tests=false -Denable_tools=false
            ninja -C build install ;;
        vpx)
            CROSS="$cross" ./configure --target="$vpx_target" --prefix="$prefix" --disable-examples --disable-tools --disable-docs --disable-unit-tests --enable-vp9-highbitdepth --enable-pic --as=nasm
            make -j"$jobs"
            make install ;;
        x264)
            ./configure "${host[@]}" "${xflags[@]}" --prefix="$prefix" --enable-static --enable-pic --disable-cli --disable-opencl --bit-depth=all
            make -j"$jobs"
            make install ;;
        x265)
            cmake -S source -B build "${cm[@]}" -DENABLE_SHARED=OFF -DENABLE_CLI=OFF -DENABLE_LIBNUMA=OFF -DENABLE_TESTS=OFF
            cmake --build build -j "$jobs"
            cmake --install build ;;
        nvcodec)
            make PREFIX="$prefix" install
            cp include/ffnvcodec/*.h "$out/licenses/$n/" ;;
        amf)
            cp -R amf/public/include "$prefix/include/AMF" ;;
        vpl)
            cmake -S . -B build "${cm[@]}" -DBUILD_EXAMPLES=OFF -DBUILD_TESTS=OFF
            cmake --build build -j "$jobs"
            cmake --install build ;;
        ffmpeg)
            if [[ "$target" == windows-x64 ]]; then
                # CMake may export its own shared GCC runtime via Libs.private.
                sed -i 's/-lgcc_s\>//g' "$prefix"/lib/pkgconfig/*.pc
            fi
            ./configure --prefix="$out" "${ff[@]}" --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib" --extra-libs="$libs" || { tail -90 ffbuild/config.log; exit 1; }
            make -j"$jobs" ffmpeg${ext} ffprobe${ext}
            cp ffmpeg${ext} ffprobe${ext} "$out/"
            cp COPYING.GPLv3 "$out/LICENSE"
            grep "^#define FFMPEG_CONFIGURATION " config.h > "$out/configuration.txt" ;;
    esac
    touch "$base/done/$n"
)
ext=""
if [[ "$target" == windows-* ]]; then ext=.exe; fi
for n in $components ffmpeg; do
    echo "Building $n"
    build_component "$n" >"$base/$n.log" 2>&1 &
    pid=$!
    wait "$pid" || { grep -iE 'error:|fatal|not found' "$base/$n.log" | head -15 || true; tail -75 "$base/$n.log"; exit 1; }
done
