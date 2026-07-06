.PHONY: docker-test docker-lint docker-build docker-up docker-e2e

docker-test:
	docker compose run --rm test

docker-lint:
	docker compose run --rm lint

docker-e2e:
	docker compose up -d agentctl
	docker compose run --rm e2e

docker-build:
	docker compose build agentctl

docker-up:
	docker compose up agentctl
