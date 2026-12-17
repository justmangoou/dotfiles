# shellcheck shell=bash
# Link files in home/ into ~. Sourced by dot.

# Files apps write on their own. Never worth tracking.
NOISE='(^|/)(fish_variables|.*\.(bak|log|lock|sock))$'
SECRET='(token|secret|passw(or)?d|api_?key)["'\'']?[[:space:]]*[:=][[:space:]]*["'\'']?[A-Za-z0-9_+/.-]{8,}|BEGIN [A-Z ]*PRIVATE KEY|ghp_[A-Za-z0-9]{20}'

tracked() { (cd "$SOURCE" && find . -type f -printf '%P\n' | sort); }
linked() { [[ "$TARGET/$1" -ef "$SOURCE/$1" ]]; }

cmd_link() {
  local rel dest stamp conflicts=0 dry=0 backup=0
  case "${1:-}" in
    '') ;;
    --dry-run) dry=1 ;;
    --backup) backup=1 ;;
    *) die "unknown option: $1" ;;
  esac
  stamp="$(date +%Y%m%d-%H%M%S)"
  while IFS= read -r rel; do
    dest="$TARGET/$rel"
    linked "$rel" && continue
    if (( ! backup )) && [[ -e "$dest" || -L "$dest" ]]; then
      printf 'Conflict: %s\n' "$dest" >&2
      conflicts=1
    fi
  done < <(tracked)
  (( conflicts == 0 )) || die "nothing linked. Back up and replace with: $REPO/dot link --backup
          or keep your copy with: $REPO/dot add <path>"
  while IFS= read -r rel; do
    linked "$rel" && continue
    printf 'link %s\n' "$rel"
    (( dry )) && continue
    if [[ -e "$TARGET/$rel" || -L "$TARGET/$rel" ]]; then
      mv -- "$TARGET/$rel" "$TARGET/$rel.$stamp.bak"
      printf 'backup %s\n' "$TARGET/$rel.$stamp.bak"
    fi
    mkdir -p -- "$(dirname -- "$TARGET/$rel")"
    ln -s -- "$SOURCE/$rel" "$TARGET/$rel"
  done < <(tracked)
  (( dry )) || link_claude_skills
}

add_file() {
  local file="$1" force="$2" rel
  rel="${file#"$TARGET"/}"
  linked "$rel" && return 0
  [[ ! -L "$file" ]] || die "is a symlink, add what it points to: $file"
  if (( ! force )) && grep -qiE -- "$SECRET" "$file"; then
    die "looks like it holds a secret, and this repo is public: $file (--force to add anyway)"
  fi
  if [[ -e "$SOURCE/$rel" ]] && ! cmp -s -- "$file" "$SOURCE/$rel"; then
    [[ -z "$(git -C "$REPO" status --porcelain -- "home/$rel")" ]] ||
      die "home/$rel has uncommitted changes; commit them first."
  fi
  mkdir -p -- "$(dirname -- "$SOURCE/$rel")"
  cp -p -- "$file" "$SOURCE/$rel"
  ln -sfn -- "$SOURCE/$rel" "$file"
  printf 'added %s\n' "$rel"
}

cmd_add() {
  local force=0 path file
  [[ "${1:-}" == --force ]] && { force=1; shift; }
  (( $# > 0 )) || die 'add needs a path.'
  for path in "$@"; do
    [[ -e "$path" ]] || die "no such file: $path"
    path="$(realpath -s -- "$path")"
    [[ "$path" == "$TARGET"/* ]] || die "not inside $TARGET: $path"
    [[ "$path/" != "$REPO"/* ]] || die "already part of the repository: $path"
    if [[ -d "$path" ]]; then
      while IFS= read -r file; do
        [[ "$file" =~ $NOISE ]] || add_file "$file" "$force"
      done < <(find "$path" -type f | sort)
    else
      add_file "$path" "$force"
    fi
  done
}

cmd_status() {
  local rel dir file
  while IFS= read -r rel; do
    linked "$rel" && continue
    if [[ ! -e "$TARGET/$rel" ]]; then printf 'missing  %s\n' "$rel"
    elif cmp -s -- "$TARGET/$rel" "$SOURCE/$rel"; then printf 'unlinked %s\n' "$rel"
    else printf 'differs  %s\n' "$rel"
    fi
  done < <(tracked)
  # New files beside tracked ones, one folder per app under ~/.config.
  for dir in "$SOURCE"/.config/*/; do
    dir="${dir#"$SOURCE"/}"
    [[ -d "$TARGET/$dir" ]] || continue
    while IFS= read -r file; do
      rel="${file#"$TARGET"/}"
      [[ -e "$SOURCE/$rel" || "$rel" =~ $NOISE ]] || printf 'new      %s\n' "$rel"
    done < <(find "$TARGET/${dir%/}" -type f | sort)
  done
  git -C "$REPO" status --short --branch
}

require_npx() {
  command -v npx >/dev/null 2>&1 || die 'npx is required; install Node.js first.'
}
