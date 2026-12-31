#!/usr/bin/env bash
set -euo pipefail

repo=$GITHUB_REPOSITORY
tag="v$VERSION"
source_dir="$RUNNER_TEMP/release-source"
packages="$RUNNER_TEMP/aethergate/packages"
names=$(python3 .github/scripts/release.py assets --version "$VERSION")
mapfile -t assets <<<"$names"

verify_assets() {
    # The digest comes from the job that assembled the release, not from the stored files.
    sha256sum --check --quiet <<<"$SUMS_SHA256  $packages/SHA256SUMS"
    python3 .github/scripts/release.py verify "$packages" --version "$VERSION"
}

# Only this workflow's own draft may be replaced. Any other release is not ours to touch.
own_draft="(.draft and .tag_name == \"$tag\" and .author.login == \"github-actions[bot]\")"
find_releases() {
    gh api --paginate "repos/$repo/releases?per_page=100" --jq ".[] | select($1) | .id"
}

check_release_collision() {
    local matches
    matches=$(find_releases "(.tag_name == \"$tag\" or .tag_name == \"$VERSION\") and ($own_draft | not)")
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
        if grep -qxF "$CANDIDATE"$'\t'"refs/tags/$tag" <<<"$refs"; then
            echo "An earlier attempt already pushed $tag."
            exit 0
        fi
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

        # A failed attempt can leave a draft with missing or partial files.
        drafts=$(find_releases "$own_draft")
        for draft in $drafts; do
            gh api --method DELETE "repos/$repo/releases/$draft"
        done
        gh release create "$tag" --repo "$repo" --verify-tag --draft "${create_flags[@]}" \
            --title "Aethergate $VERSION" --notes-file "$source_dir/notes.md"

        cd "$packages"
        gh release upload "$tag" --repo "$repo" "${assets[@]/#/./}"

        expected=$(sha256sum -- "${assets[@]}" | jq -Rn '
            [inputs | split("  ") | {name: .[1], digest: ("sha256:" + .[0])}] | sort_by(.name)
        ')
        release_id=$(find_releases "$own_draft")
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
