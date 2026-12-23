# Demo GIF for the README.
#
# Regenerate with `vhs assets/demo.tape` from the repository root, against a
# throwaway Bazarr connected to a throwaway Radarr, and with BAZARR_BASE_URL and
# BAZARR_API_KEY exported in the calling shell. The library needs a few movies
# with a language profile that wants English subtitles and none on disk;
# Metropolis is movie 2. The tape uploads a subtitle for it, so delete that
# subtitle before recording again.

Output assets/demo.gif

Require bazarr
Require jq

Set Shell "bash"
Set FontSize 16
Set Width 1280
Set Height 560
Set Padding 24
Set TypingSpeed 40ms
Set Theme "Catppuccin Mocha"

Hide
Type "export PS1='$ ' && cd $(mktemp -d)"
Enter
Type "printf '1\n00:00:01,000 --> 00:00:04,000\nMetropolis\n' > metropolis.srt"
Enter
Type "clear"
Enter
Sleep 500ms
Show

Type "bazarr movies wanted list"
Sleep 500ms
Enter
Sleep 4s

Type "clear && bazarr movies subtitles upload 2 --language en --file metropolis.srt"
Sleep 500ms
Enter
Sleep 4s

Type "clear && bazarr movies wanted list"
Sleep 500ms
Enter
Sleep 4s

Type "clear && bazarr search 'beverly'"
Sleep 500ms
Enter
Sleep 3s

Type `bazarr -o json episodes wanted list | jq -r '.data[] | [.episode_number, .episodeTitle] | @tsv'`
Sleep 500ms
Enter
Sleep 5s
