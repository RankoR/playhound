#!/usr/bin/env bash
# Keeps the one issue about the result of the live check.
#
# Usage: live-check-issue.sh <exit status of the live check> <report.md>
#
# `gh` needs GH_TOKEN and GH_REPO. OWNER is the user who gets a new issue. The
# GITHUB_* variables are the default ones of GitHub Actions.

set -euo pipefail

# Lengths in bytes: never less than the characters that GitHub counts.
export LC_ALL=C

readonly status="$1"
readonly report_file="$2"
readonly label="live-check"
readonly title="Live check: Google Play answers changed"
readonly bot="github-actions[bot]"
readonly max_body=65536
readonly run_url="${GITHUB_SERVER_URL}/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}"

# Prints the keys in the last line of a text, one on each line. Prints nothing
# when the last line is not a list of keys.
keys_of() {
  local last
  last="$(tail -n 1 <<< "$1")"
  if [[ "${last}" =~ ^'<!-- live-check: '([a-z0-9_.-]+(' '[a-z0-9_.-]+)*)' -->'$ ]]; then
    tr ' ' '\n' <<< "${BASH_REMATCH[1]}" | sort -u
  fi
}

# Prints a Markdown list of the keys that are in the first list only.
only_in_first() {
  comm -23 <(printf '%s\n' "$1") <(printf '%s\n' "$2") | sed -n "s/..*/- \`&\`/p"
}

if [[ "${status}" != 0 && "${status}" != 2 ]]; then
  echo "The check has no result (exit status: ${status:-none}). The issue stays as it is."
  exit 0
fi
if [[ ! -s "${report_file}" ]]; then
  if [[ "${status}" == 2 ]]; then
    echo "::error::A break is confirmed, but its report is missing. The issue stays as it is."
    exit 1
  fi
  echo "The report is missing. The issue stays as it is."
  exit 0
fi

# Not `gh issue list --label`: it asks the search index, which can miss a new
# issue. Everybody can copy the title, so only the label and the author count.
# This endpoint returns pull requests too.
issues="$(gh api --method GET --paginate 'repos/{owner}/{repo}/issues' \
  -f state=open -f labels="${label}" -f sort=created -f direction=asc -f per_page=100 \
  --jq '.[] | "\(.number) \(.user.login) \(has("pull_request"))"')"
issue=""
while read -r number author is_pull_request; do
  if [[ "${author}" == "${bot}" && "${is_pull_request}" == false ]]; then
    issue="${number}"
    break
  fi
done <<< "${issues}"

if [[ "${status}" == 0 ]]; then
  if [[ -n "${issue}" ]]; then
    gh issue close "${issue}" --comment "Everything works again: [live check](${run_url})."
  fi
  exit 0
fi

report="$(< "${report_file}")"
keys="$(keys_of "${report}")"
if [[ -z "${keys}" ]]; then
  echo "::error::The report of the live check does not end with the keys of the breaks."
  exit 1
fi

intro="The daily [live check](${run_url}) found that Google Play changed something that PlayHound relies on. The check updates this issue and closes it when everything works again."
body="${intro}"$'\n\n'"${report}"
if (( ${#body} > max_body )); then
  # The note stands before the report: the cut can be inside a table or a code
  # block.
  intro+=" The report is too long for an issue, so its end is missing here. The run has the full report."
  last="$(tail -n 1 <<< "${report}")"
  start="${report:0:max_body - ${#intro} - ${#last} - 4}"
  # Drop the last line, which is not complete.
  body="${intro}"$'\n\n'"${start%$'\n'*}"$'\n\n'"${last}"
fi

if [[ -n "${issue}" ]]; then
  old_body="$(gh api "repos/{owner}/{repo}/issues/${issue}" --jq '.body // ""')"
  old_keys="$(keys_of "${old_body//$'\r'/}")"
  if [[ "${keys}" != "${old_keys}" ]]; then
    new="$(only_in_first "${keys}" "${old_keys}")"
    gone="$(only_in_first "${old_keys}" "${keys}")"
    comment="The list of breaks changed: [live check](${run_url})."
    comment+="${new:+$'\n\nNew:\n\n'${new}}"
    # A check that could not run is missing in the report too.
    comment+="${gone:+$'\n\nNot confirmed this time:\n\n'${gone}}"
    # Before the new body: if one of the two calls fails, the next run still sees
    # the difference.
    printf '%s' "${comment}" | gh issue comment "${issue}" --body-file -
  fi
  printf '%s' "${body}" | gh issue edit "${issue}" --body-file -
  exit 0
fi

labels="$(gh api --paginate 'repos/{owner}/{repo}/labels?per_page=100' --jq '.[].name')"
if ! grep -qixF -e "${label}" <<< "${labels}"; then
  gh label create "${label}" --color d93f0b --description "Opened by the daily live check of Google Play"
fi
url="$(printf '%s' "${body}" | gh issue create --title "${title}" --label "${label}" --body-file -)"
echo "${url}"

# Nobody has to watch the repository to hear about an assignment. A call of its
# own, because `gh issue create` opens no issue when it cannot assign it. GitHub
# can also ignore the user without an error, so look at the answer.
assignees="$(gh api --method POST "repos/{owner}/{repo}/issues/${url##*/}/assignees" \
  -f "assignees[]=${OWNER}" --jq '.assignees[].login')" || assignees=""
if [[ -z "${assignees}" ]]; then
  echo "::warning::The issue ${url} could not be assigned to ${OWNER}."
fi
