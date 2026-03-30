# reqx

A fast command-line HTTP client. Send requests, save and replay them, manage per-environment variables, browse history, test against a built-in local server — all without leaving the terminal.

---

## Installation

**Requirements:** Rust 1.75 or later

```bash
git clone https://github.com/YOUR_USERNAME/reqx
cd reqx
cargo install --path .
```

```bash
reqx --version
reqx --help
```

All data is stored in `~/.reqx/`.

---

## Quick start

```bash
reqx send GET https://httpbin.org/get
reqx send POST https://httpbin.org/post -H "Content-Type: application/json" -d '{"name":"alice"}'
```

---

## Commands

| Command | Description |
|---|---|
| `send` | Send a one-off request |
| `save` | Save a request for later reuse |
| `run` | Execute a saved request |
| `list` | List saved requests |
| `show` | Show details of a saved request |
| `delete` / `rm` | Delete a saved request |
| `history` | Browse past requests |
| `env` | Manage environments |
| `auth` | Manage auth profiles |
| `serve` | Start a local echo server for testing |
| `export` | Export a request as a curl command |
| `import` | Import a curl command |
| `import-collection` | Import a Postman collection JSON |
| `graphql` | Fetch a GraphQL schema via introspection |
| `ws` | Open an interactive WebSocket session |

---

## Sending requests

```bash
reqx send GET  https://api.example.com/users
reqx send POST https://api.example.com/users \
  -H "Content-Type: application/json" \
  -H "Authorization: Bearer TOKEN" \
  -d '{"name":"alice","role":"admin"}'

reqx send PUT https://api.example.com/users/1 \
  -d '{"role":"superadmin"}'

reqx send DELETE https://api.example.com/users/1
```

**All supported flags for `send` and `save`:**

| Flag | Description |
|---|---|
| `METHOD URL` | Required positional arguments |
| `-H "Key: Value"` | Add a header (repeatable) |
| `-d "body"` | Raw request body |
| `-d @file.json` | Read body from a file |
| `-F key=value` | URL-encoded form field (repeatable) |
| `--multipart key=value` | Multipart text field (repeatable) |
| `--multipart file=@path` | Multipart file upload (repeatable) |
| `-P key=value` | URL query parameter (repeatable) |
| `--auth user:pass` | Basic auth shorthand |
| `--bearer TOKEN` | Bearer token shorthand |
| `--timeout SECS` | Request timeout in seconds (default: 30) |
| `-k` / `--insecure` | Accept self-signed TLS certificates |
| `--no-follow` | Do not follow 3xx redirects |
| `-v` / `--verbose` | Show request and response headers |
| `-o FILE` | Save response body to a file (`send` only) |

### Form data

```bash
reqx send POST https://api.example.com/login \
  --form username=alice \
  --form password=secret
```

### File upload (multipart)

```bash
reqx send POST https://api.example.com/upload \
  --multipart description="profile picture" \
  --multipart avatar=@/path/to/photo.jpg
```

### Query parameters

```bash
reqx send GET https://api.example.com/users \
  --param page=2 \
  --param limit=25 \
  --param sort=created_at
```

### Auth shorthands

```bash
reqx send GET https://api.example.com/me --bearer eyJhbGci...
reqx send GET https://httpbin.org/basic-auth/user/pass --auth user:pass
```

### TLS and redirects

```bash
reqx send GET https://self-signed.internal/api -k
reqx send GET https://httpbin.org/redirect/3 --no-follow
```

### Save response to file

```bash
reqx send GET https://api.example.com/report.csv -o report.csv
```

---

## Saving and running requests

```bash
reqx save get-users GET https://api.example.com/users \
  -H "Authorization: Bearer {{TOKEN}}" \
  --collection "User API" \
  --desc "List all users"

reqx run get-users
```

Save and immediately run:

```bash
reqx save create-user POST https://api.example.com/users \
  -H "Content-Type: application/json" \
  -d '{"name":"{{NAME}}"}' \
  --run
```

Override variables at run time:

```bash
reqx run create-user --var NAME=bob --var TOKEN=secret123
```

Run with a different environment:

```bash
reqx run get-users --env prod
```

---

## Environments

Environments let you switch between dev, staging, and prod without changing your saved requests. Use `{{VAR}}` placeholders in URLs, headers, and bodies.

```bash
reqx env new dev
reqx env set dev BASE_URL=https://dev.api.example.com
reqx env set dev TOKEN=dev-secret

reqx env new prod
reqx env set prod BASE_URL=https://api.example.com
reqx env set prod TOKEN=prod-secret

reqx env use dev
```

```bash
reqx save list-users GET "{{BASE_URL}}/users" \
  -H "Authorization: Bearer {{TOKEN}}"

reqx run list-users
reqx run list-users --env prod
```

**Environment commands:**

```bash
reqx env list               # list all environments
reqx env show dev           # show variables in dev
reqx env unset dev TOKEN    # remove a variable
reqx env clear              # deactivate the current environment
reqx env delete staging     # delete an environment
```

---

## Auth profiles

Store named auth configurations for quick reuse.

```bash
reqx auth new github bearer '{"token":"ghp_xxxx"}'
reqx auth new internal basic '{"user":"admin","pass":"secret"}'

reqx auth list
reqx auth show github
reqx auth delete github
```

---

## History

Every request is automatically saved.

```bash
reqx history              # show last 20
reqx history --limit 50   # show last 50
reqx history --show 3     # display full response for entry #3
reqx history --clear      # wipe all history
```

---

## Local echo server

Start a local server that echoes every request back as JSON. Perfect for testing your saved requests without a real API.

```bash
reqx serve
reqx serve --port 3000
reqx serve --port 3000 --verbose
```

Every request returns:

```json
{
  "reqx_echo": true,
  "method": "POST",
  "path": "/api/users",
  "headers": { "Content-Type": "application/json" },
  "body": { "name": "alice" },
  "query": {}
}
```

Test your saved requests against it:

```bash
reqx env set dev BASE_URL=http://localhost:8080
reqx run create-user
```

---

## curl import and export

```bash
reqx import "curl -X POST 'https://api.example.com/users' \
  -H 'Content-Type: application/json' \
  -d '{\"name\":\"alice\"}'"

reqx import "curl https://api.example.com/users" --save list-users

reqx import "curl https://httpbin.org/get" --save httpbin-get --run

reqx export list-users
```

---

## Postman collection import

```bash
reqx import-collection ./my-collection.json
reqx import-collection ./my-collection.json --collection "My API"
```

---

## GraphQL

```bash
reqx graphql https://api.example.com/graphql
reqx graphql https://api.example.com/graphql --save gql-schema
```

---

## WebSocket

```bash
reqx ws wss://echo.websocket.org
reqx ws wss://api.example.com/ws \
  -H "Authorization: Bearer TOKEN" \
  --verbose
```

Type messages and press Enter to send. Press Ctrl+C to disconnect.

---

## Listing and managing saved requests

```bash
reqx list
reqx list --collection "User API"
reqx show create-user
reqx delete old-request
reqx rm old-request
```

---

## Data storage

All data is plain JSON in `~/.reqx/`:

```
~/.reqx/
├── requests.json           saved requests
├── history.json            last 500 requests
├── config.json             active environment
├── auth_profiles.json      auth profiles
└── environments/
    ├── dev.json
    ├── staging.json
    └── prod.json
```

---

## Project structure

```
src/
├── main.rs         CLI definition (clap) and all command handlers
├── models.rs       Data types: SavedRequest, HistoryEntry, Environment, AuthProfile
├── storage.rs      JSON persistence layer (~/.reqx/)
├── http.rs         HTTP execution, variable substitution, curl import/export
├── output.rs       Colored terminal output and pretty-printing
├── serve.rs        Built-in local echo server (tiny_http)
├── graphql.rs      GraphQL introspection
└── ws.rs           Interactive WebSocket client (tokio-tungstenite)
```

---

## License

MIT
