#!/usr/bin/env bash
set -euo pipefail

repo=$GITHUB_REPOSITORY
tag="v$VERSION"
source_dir="$RUNNER_TEMP/release-source"
assets=(
    "Aethergate-$VERSION-x86_64.AppImage"
    "aethergate_${VERSION}-1_amd64.deb"
    "aethergate-$VERSION-1.x86_64.rpm"
    "Aethergate-$VERSION-windows-x86_64.exe"
    SHA256SUMS
)

verify_assets() (
    cd "$RUNNER_TEMP/aethergate/packages"
    sha256sum -- "${assets[@]:0:${#assets[@]}-1}" | diff - SHA256SUMS
    sha256sum --check --strict SHA256SUMS
)

check_release_collision() {
    local matches
    matches=$(gh api --paginate "repos/$repo/releases?per_page=100" \
        --jq ".[] | select(.tag_name == \"$tag\" or .tag_name == \"$VERSION\") | .id")
    if [[ -n $matches ]]; then
        echo "A GitHub release already exists for $VERSION." >&2
        exit 1
    fi
}

case "$1" in
    push)
        verify_assets
        git fetch --no-tags "$source_dir/candidate.bundle" HEAD
        test "$(git rev-parse FETCH_HEAD)" = "$CANDIDATE"
        test "$(git rev-list --parents -n 1 "$CANDIDATE")" = "$CANDIDATE $GITHUB_SHA"
        git checkout --detach "$CANDIDATE"
        test "$(python3 .github/scripts/release.py check)" = "$VERSION"

        check_release_collision
        git_remote=(git -c credential.helper= -c 'credential.helper=!gh auth git-credential')
        refs=$("${git_remote[@]}" ls-remote origin refs/heads/main "refs/tags/$tag" "refs/tags/$VERSION")
        if [[ $refs != "$GITHUB_SHA"$'\t'refs/heads/main ]]; then
            echo "main advanced or a tag already exists for $VERSION. Inspect Git refs before retrying." >&2
            exit 1
        fi
        git tag "$tag" "$CANDIDATE"
        "${git_remote[@]}" push --atomic origin "$CANDIDATE:refs/heads/main" "refs/tags/$tag"
        ;;
    publish)
        verify_assets
        test "$(gh api "repos/$repo/git/ref/tags/$tag" --jq .object.sha)" = "$CANDIDATE"
        check_release_collision

        create_flags=()
        latest=true
        prerelease=false
        if [[ $VERSION == *-* ]]; then
            create_flags+=(--prerelease)
            latest=false
            prerelease=true
        fi

        gh release create "$tag" --repo "$repo" --verify-tag --draft "${create_flags[@]}" \
            --title "Aethergate $VERSION" --notes-file "$source_dir/notes.md"

        cd "$RUNNER_TEMP/aethergate/packages"
        gh release upload "$tag" --repo "$repo" "${assets[@]/#/./}"

        expected=$(sha256sum -- "${assets[@]}" | jq -Rn '
            [inputs | split("  ") | {name: .[1], digest: ("sha256:" + .[0])}] | sort_by(.name)
        ')
        release_id=$(gh api --paginate "repos/$repo/releases?per_page=100" \
            --jq ".[] | select(.tag_name == \"$tag\" and .draft) | .id")
        [[ $release_id =~ ^[0-9]+$ ]]
        gh api --paginate --slurp "repos/$repo/releases/$release_id/assets?per_page=100" |
            jq -e --argjson expected "$expected" '
                add | all(.state == "uploaded") and
                ((map({name, digest}) | sort_by(.name)) == $expected)
            ' >/dev/null
        test "$(gh api "repos/$repo/git/ref/tags/$tag" --jq .object.sha)" = "$CANDIDATE"
        gh api --method PATCH "repos/$repo/releases/$release_id" \
            -F draft=false -F "prerelease=$prerelease" -f "make_latest=$latest" --jq .html_url
        ;;
    *)
        echo 'Expected push or publish.' >&2
        exit 2
        ;;
esac
