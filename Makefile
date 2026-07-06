.PHONY: docker-test docker-lint docker-build docker-up

docker-test:
	docker compose run --rm test

docker-lint:
	docker compose run --rm lint

docker-build:
	docker compose build agentctl

docker-up:
	docker compose up agentctl
