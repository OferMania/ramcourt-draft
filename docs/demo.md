# Things to Demo

- RamCourt!!! Here was the presentation from the other day:
https://docs.google.com/presentation/d/1PPv4PlL9Ud5VGbdxSyItV41w2uNvXuZgY81LN740W7c/edit?usp=sharing

- the version guard in two terminals (ACID/transaction like):
```
server$ cargo build
server$ cargo run
client-1$ curl -i -X GET http://localhost:8080/health
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Hello World" }'
client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown" }'
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Goodbye World", "version":"f57962a8-6fc0-4206-9d00-ce5992d7fb1a" }'
client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown", "version":"f57962a8-6fc0-4206-9d00-ce5992d7fb1a" }'
client-1$ sleep 1
client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown", "version":"66ca54b6-67be-4030-83cd-4c26e23574ca" }'
```

- hard kill the server and show the data surviving
```
server$ cargo build
server$ cargo run
client-2$ curl -i -X GET http://localhost:8080/health
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:ijkl -H "Content-Type: application/json" -d '{"value": "Here is value1", "duration_secs": 300 }'
client-2$ curl -i -X GET http://localhost:8080/kv/abcd:ijkl
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:ijkl -H "Content-Type: application/json" -d '{"value": "Here is value2", "duration_secs": 300, "version":"9bffaa74-fcf0-4020-a100-ff16ffab4003" }'
client-2$ curl -i -X GET http://localhost:8080/kv/abcd:ijkl
server$ Ctrl+C (wait 5 seconds)
client-2$ curl -i -X GET http://localhost:8080/health
client-2$ curl -i -X GET http://localhost:8080/kv/abcd:ijkl
server$ cargo run
client-2$ curl -i -X GET http://localhost:8080/kv/abcd:ijkl
```

- renew the key!!!
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:ijkl -H "Content-Type: application/json" -d '{}'
client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:ijkl -H "Content-Type: application/json" -d '{"version":"9bffaa74-fcf0-4020-a100-ff16ffab4003" }'

- try to break recovery (there might be a way!!!)
challenge folks to describe how they might do this...

- clstr tests running (copy-paste "http-api" as stage field in clstr.yaml if needed)
```
server$ ./clstr next
server$ ./clstr next
server$ ./clstr next
```

