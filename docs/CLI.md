# envgg

This document contains the help content for the `envgg` command-line program.

**Command Overview:**

* [`envgg`↴](#envgg)
* [`envgg run`↴](#envgg-run)
* [`envgg secrets`↴](#envgg-secrets)
* [`envgg set`↴](#envgg-set)
* [`envgg delete`↴](#envgg-delete)
* [`envgg fill`↴](#envgg-fill)
* [`envgg gui`↴](#envgg-gui)
* [`envgg vars`↴](#envgg-vars)
* [`envgg export`↴](#envgg-export)

## `envgg`

Run commands with environment variables with secrets resolved from the system keyring

**Usage:** `envgg [OPTIONS] [ENV] -- <CMD>...
       envgg <COMMAND>`

Examples:
  envgg -- npm start                            # .env
  envgg development -- npm start                # .env.development
  envgg p -- tsx src/index.ts                   # .env.production
  envgg --env-file .my-unique-env -- npm start  # a specific env file
  envgg -l MY_SECRET -- npm build               # a secret from the keyring (no .env file)
  envgg -l DB_URL=PROD_DB_URL -- npm build      # a keyring secret under another name
  envgg run p -- tsx src/index.ts               # same as without `run`

Exit codes when running a command:
  its own    the command ran
  125        envgg failed before running it
  126        the command was found but could not be run
  127        the command was not found

###### **Subcommands:**

* `run` — Run a command with the variables from a .env file (same as omitting `run`)
* `secrets` — List the secrets stored in the `envgg` namespace of the system keyring
* `set` — Add or update a secret (the value is prompted for, or read from stdin if piped)
* `delete` — Delete a secret
* `fill` — Replace every `KEY` and `KEY=envgg:NAME` line in a .env file with its plaintext value from the keyring
* `gui` — Open the GUI manager
* `vars` — Print the variable names used by the .env files in the current folder
* `export` — Write all secrets as plaintext to a file

###### **Arguments:**

* `<ENV>` — Environment to load from .env.<ENV>, also as d, s, p, t or l [default: .env]

  Possible values: `development`, `staging`, `production`, `test`, `local`

* `<CMD>` — Command and arguments to run (after `--`)

###### **Options:**

* `--env-file <FILE>` — Load this env file instead of .env or .env.<ENV>
* `-l`, `--load <NAME[=SECRET]>` — Load a secret from the keyring instead of a .env file (repeatable)



## `envgg run`

Run a command with the variables from a .env file (same as omitting `run`)

**Usage:** `envgg run [OPTIONS] [ENV] -- <CMD>...`

###### **Arguments:**

* `<ENV>` — Environment to load from .env.<ENV>, also as d, s, p, t or l [default: .env]

  Possible values: `development`, `staging`, `production`, `test`, `local`

* `<CMD>` — Command and arguments to run (after `--`)

###### **Options:**

* `--env-file <FILE>` — Load this env file instead of .env or .env.<ENV>
* `-l`, `--load <NAME[=SECRET]>` — Load a secret from the keyring instead of a .env file (repeatable)



## `envgg secrets`

List the secrets stored in the `envgg` namespace of the system keyring

**Usage:** `envgg secrets`



## `envgg set`

Add or update a secret (the value is prompted for, or read from stdin if piped)

**Usage:** `envgg set <NAME>`

###### **Arguments:**

* `<NAME>` — Secret name, in UPPER_SNAKE_CASE



## `envgg delete`

Delete a secret

**Usage:** `envgg delete [OPTIONS] <NAME>`

###### **Arguments:**

* `<NAME>` — Name of the secret to delete

###### **Options:**

* `-y`, `--yes` — Delete without asking for confirmation



## `envgg fill`

Replace every `KEY` and `KEY=envgg:NAME` line in a .env file with its plaintext value from the keyring

**Usage:** `envgg fill [OPTIONS] [ENV]`

###### **Arguments:**

* `<ENV>` — Environment to fill .env.<ENV>, also as d, s, p, t or l [default: .env]

  Possible values: `development`, `staging`, `production`, `test`, `local`


###### **Options:**

* `--env-file <FILE>` — Fill this env file instead of .env or .env.<ENV>



## `envgg gui`

Open the GUI manager

**Usage:** `envgg gui`



## `envgg vars`

Print the variable names used by the .env files in the current folder

**Usage:** `envgg vars`



## `envgg export`

Write all secrets as plaintext to a file

**Usage:** `envgg export [OPTIONS] [FILE]`

###### **Arguments:**

* `<FILE>` — File to write

  Default value: `.env.bak`

###### **Options:**

* `-f`, `--force` — Overwrite the file if it already exists



