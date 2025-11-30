# Build the project
build:
  cargo build -r

# Run the project
run *args:
  cargo run -r -- {{ args }}

# Build the project (debug)
build-debug:
  cargo build

# Run the project (debug)
run-debug *args:
  cargo run -- {{ args }}

# Fix things in clippy
clippy-fix:
  cargo clippy --all-targets --no-deps --fix --allow-staged

# Format all files
fmt:
  cargo fmt
  taplo format
  nixpkgs-fmt .
  -markdownlint-cli2 --fix .

# Lint the code
lint:
  cargo clippy --all-targets --no-deps

# Check formatting and lint
check: lint
  cargo fmt -- --check
  nixpkgs-fmt --check .
  markdownlint-cli2 --fix .

benchmark:
    perf record -F 99 --call-graph dwarf -- env CARGO_PROFILE_RELEASE_DEBUG=true cargo run --release -- \
        amin anewer atime cmin cnewer context ctime daystart delete depth empty exec execdir executable \
        false files0-from fls follow fprint fprint0 fprintf fstype gid group ignore_readdir_race ilname \
        iname inum iregex iwholename links lname ls maxdepth mindepth mmin mount mtime name newer nogroup \
        noignore_readdir_race noleaf nouser nowarn okdir path perm print print0 printf prune quit \
        readable regex regextype size true type uid used user warn wholename writable xdev xtype
    perf report --stdio --percent-limit=3 > perf-report-small.txt

benchmark-heavy:
    perf record -F 99 --call-graph dwarf -- env CARGO_PROFILE_RELEASE_DEBUG=true cargo run --release -- \
        AR AR_FOR_BUILD AS AS_FOR_BUILD CC CC_FOR_BUILD CONFIG_SHELL CXX CXX_FOR_BUILD HOST_PATH \
        IN_NIX_SHELL LD LD_FOR_BUILD NIX_BINTOOLS NIX_BINTOOLS_FOR_BUILD \
        NIX_BINTOOLS_WRAPPER_TARGET_BUILD_X86_64_UNKNOWN_LINUX_GNU \
        NIX_BINTOOLS_WRAPPER_TARGET_HOST_X86_64_UNKNOWN_LINUX_GNU NIX_BUILD_CORES NIX_BUILD_TOP NIX_CC \
        NIX_CC_FOR_BUILD NIX_CC_WRAPPER_TARGET_BUILD_X86_64_UNKNOWN_LINUX_GNU \
        NIX_CC_WRAPPER_TARGET_HOST_X86_64_UNKNOWN_LINUX_GNU NIX_CFLAGS_COMPILE \
        NIX_CFLAGS_COMPILE_FOR_BUILD NIX_ENFORCE_NO_NATIVE NIX_HARDENING_ENABLE NIX_LDFLAGS \
        NIX_LDFLAGS_FOR_BUILD NIX_STORE NM NM_FOR_BUILD OBJCOPY OBJCOPY_FOR_BUILD OBJDUMP \
        OBJDUMP_FOR_BUILD RANLIB RANLIB_FOR_BUILD READELF READELF_FOR_BUILD SIZE SIZE_FOR_BUILD \
        SOURCE_DATE_EPOCH STRINGS STRINGS_FOR_BUILD STRIP STRIP_FOR_BUILD TEMP TEMPDIR TMP TMPDIR \
        STRUCTED_ATTRS BUILD_INPUTS BUILD_PHASE BUILDER CMAKE_FLAGS CONFIGURE_FLAGS DEPS_BUILD_BUILD \
        DEPS_BUILD_BUILD_PROPAGATED DEPS_BUILD_TARGET DEPS_BUILD_TARGET_PROPAGATED DEPS_HOST_HOST \
        DEPS_HOST_HOST_PROPAGATED DEPS_TARGET_TARGET DEPS_TARGET_TARGET_PROPAGATED DO_CHECK \
        DO_INSTALL_CHECK DONT_ADD_DISABLE_DEP_TRACK MESON_FLAGS NAME NATIVE_BUILD_INPUTS OUT OUTPUTS \
        PATCHES PHASES PREFER_LOCAL_BUILD PROPAGATED_BUILD_INPUTS PROPAGATED_NATIVE_BUILD_INPUTS SHELL \
        SHELL_HOOK STDENV STRICT_DEPS SYSTEM PATH XDG_DATA_DIRS
    perf report --stdio --percent-limit=3 --no-children > perf-report-small.txt
