# API setup

On first start MediaBot shows **Set up keys**; later open **Settings → Providers**. **Get a key…** opens the right page and **Remove** deletes a stored key. Keys are stored in Windows Credential Manager or the Linux keyring, not in a file.

MediaBot needs TMDB or TheTVDB; with both, choose the default for movies and for series under **Settings → General**.

## TMDB
1. Create a free account at themoviedb.org.
2. Settings → API → request a key.
3. Paste the API key or the read access token and press **Save and test**.

## TheTVDB
1. Create an account at thetvdb.com and open Dashboard → API keys.
2. Enter the key and press **Save and test**. The PIN is needed only for "user-supported" keys; it belongs to a paid TheTVDB subscription.

## OpenSubtitles.com (needed for subtitles)
1. Create an account at opensubtitles.com (not the older .org site).
2. Profile → API consumers → create a consumer and copy its key.
3. Enter the key, user name and password, then **Save and test**. The remaining downloads for today are shown.

Searching needs the key; downloading also needs the login. Limits depend on your account.

## FFprobe (needed for media information)
Part of FFmpeg. It is found on `PATH`, or set the full path under **Settings → Advanced**.
Without it everything works except the media table and `{vf}`-type values that are not in the file name.

