# caching_proxy_cli_tools_rust
a CLI tool that starts a caching proxy server, it will forward requests to the actual server and cache the responses. If the same request is made again, it will return the cached response instead of forwarding the request to the server.

## Setup
```
cargo build -r
cd ./target/release
caching-proxy -o example.com -p 3000
```

## Docker Setup
```
docker compose -p caching-proxy -f docker/docker-compose.yml up -d
```

## How to use
```caching-proxy --port <number> --origin <url>```

- --port is the port on which the caching proxy server will run.<br>
- --origin is the URL of the server to which the requests will be forwarded.

```caching-proxy --clear-cache```
- a way to clear the cache

Development Time: about 8 hrs (exclude rest time, start at 8 March 2026, end at 10 March 2026)
