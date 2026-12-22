[private]
image := "ghcr.io/riipandi/kiseri"

[doc('Start the test databases')]
[group('container')]
compose-up:
    @docker compose up --detach --remove-orphans --wait

[doc('Stop the test databases')]
[group('container')]
compose-down:
    @docker compose down --remove-orphans

[doc('Restart the test databases, or only the services named')]
[group('container')]
compose-restart *services:
    @docker compose restart {{ services }}

[doc('Pull the test database images')]
[group('container')]
compose-pull:
    @docker compose pull

[doc('Open psql on the test database')]
[group('container')]
[no-exit-message]
compose-psql db="kiseri_test":
    @docker compose exec pgsql psql -U kiseri -d {{ db }}

[doc('Follow the container logs')]
[group('container')]
compose-logs *services:
    @docker compose logs --follow {{ services }}

[confirm("Delete the test database volumes?")]
[doc('Stop the test databases and delete their volumes')]
[group('container')]
compose-cleanup:
    @docker compose down --remove-orphans --volumes

[doc('Build the Kiseri CLI image')]
[group('container')]
docker-build tag="dev":
    docker build -f packaging/docker/Dockerfile -t {{ image }}:{{ tag }} .

[doc('Run the Kiseri CLI image against the current directory')]
[group('container')]
docker-run tag="dev" *args:
    docker run --rm -it -v "$PWD:/work" -e DATABASE_URL {{ image }}:{{ tag }} {{ args }}

# On the compose network a database URL names the service as its host (pgsql, mysql, mariadb, libsql, mssql), not localhost.
[doc('Run the Kiseri CLI image against the test databases: `just docker-exec migration:status`')]
[group('container')]
[no-exit-message]
[positional-arguments]
docker-exec *args:
    @docker run --rm -it --network kiseri_intranet -v "$PWD:/work" -e DATABASE_URL {{ image }}:dev "$@"

# The release tags (X.Y.Z, X.Y) are multi-arch images that docker.yml pushes; a local push stays on a dev tag.
[doc('Push the Kiseri CLI image, under the dev tag unless one is named')]
[group('container')]
docker-push tag="dev":
    @docker push {{ image }}:{{ tag }}
