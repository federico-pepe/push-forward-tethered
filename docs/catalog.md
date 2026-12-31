# Catalog of add-ons

The catalog is a list of add-ons that you can install with one command. It is the file [catalog/catalog.json](../catalog/catalog.json) in this repo. It holds no programs: each entry names a repo on GitHub, and the program comes from there.

CAUTION: An add-on is a program that runs on your computer with your rights. Install only add-ons of authors that you trust. We compare the download with the hash that GitHub has for it. This finds a damaged file. It does not find a harmful add-on.

## Install and update

1. Show the add-ons: `push-forward-tethered catalog`.
2. Install one: `push-forward-tethered install ADD-ON`.
3. Start it: `push-forward-tethered run ADD-ON`.
4. Look for newer versions: `push-forward-tethered update`. This command changes nothing.
5. Install a newer version: `push-forward-tethered update ADD-ON`.

An update keeps the files that you or the add-on made. If the new version has a file with the same name, the new file replaces yours. The full version before, with your files, goes to the folder `old-add-ons`.

If a folder in the current directory has the name of the add-on, `install` takes this folder and not the catalog.

If a firewall program, for example Little Snitch, asks about `push-forward-tethered`, permit the connection. Then do the command again. The first one ends after 5 seconds with `timeout`.

If there is no internet, `catalog` shows the last list and how old it is. GitHub permits 60 requests in an hour. Thus the program asks for the version of an add-on again only after 6 hours. `update ADD-ON` always asks.

## Add your add-on

Write the add-on with the [guide](add-ons.md). Then:

1. Put the folder of the add-on into a `.tar.gz`. `manifest.json` is in the top folder of the archive, or in one folder below it.
2. Write the version into `manifest.json`, for example `1.2.0`.
3. Make a release on GitHub with the same version as its tag, for example `v1.2.0`. Add the `.tar.gz` to it.
4. Add an entry to `catalog/catalog.json` in your copy of this repo.
5. Try the entry before you send it. The commands are in the next section.
6. Open a pull request.

```json
{
  "id": "my-addon",
  "name": "My add-on",
  "description": "What it does, in one sentence",
  "needs": "Node.js",
  "author": "your-name",
  "homepage": "https://github.com/your-name/my-addon",
  "github_repo": "your-name/my-addon",
  "asset_name": "my-addon.tar.gz"
}
```

| Field | What it is |
|---|---|
| `id` | The `id` in your `manifest.json`. If they differ, the add-on is not installed. The ids of the [built-in modules](modules.md) are not free |
| `github_repo` | `owner/name`. The repo must be public |
| `asset_name` | The name of the file in the release. It must be the same in each release |
| `needs` | What the user must install first, for example `Node.js` or `Python 3`. The app and `catalog` show "Needs Node.js". If the add-on needs nothing, leave the field out |
| `name`, `description`, `author`, `homepage` | Text for the user |

One file is for all systems. If the add-on has a program for each system, put all of them into it and use `exec_platforms`. The download can have 50 MB at most.

For a new version, make a new release. The catalog does not change. The program does not offer pre-releases.

## Try an entry

Push your copy of the catalog to a branch on GitHub. Then give its address and a new settings folder:

```
push-forward-tethered catalog --folder try --catalog https://raw.githubusercontent.com/your-name/push-forward-tethered/my-branch/catalog/catalog.json
```

`install` takes the same two options.
