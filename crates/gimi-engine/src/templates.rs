/// Built-in pipeline templates that ship with the gimi binary.
/// Return the YAML content for a named built-in template.
pub fn get_template(name: &str) -> Option<&'static str> {
    match name {
        "basic-ci" => Some(BASIC_CI),
        "docker-build-push" => Some(DOCKER_BUILD_PUSH),
        "blue-green-deploy" => Some(BLUE_GREEN_DEPLOY),
        "db-migration" => Some(DB_MIGRATION),
        _ => None,
    }
}

/// List all available template names.
pub fn list_templates() -> Vec<&'static str> {
    vec!["basic-ci", "docker-build-push", "blue-green-deploy", "db-migration"]
}

const BASIC_CI: &str = r#"version: "1"
name: basic-ci

variables:
  app_name: my-app

stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "Building ${app_name}..."
        timeout: 10m

  - name: test
    depends_on: [build]
    steps:
      - name: unit-tests
        type: shell
        run: echo "Running unit tests..."
        timeout: 5m

  - name: lint
    parallel_with: test
    steps:
      - name: format-check
        type: shell
        run: echo "Checking formatting..."
      - name: lint-check
        type: shell
        run: echo "Running linter..."
"#;

const DOCKER_BUILD_PUSH: &str = r#"version: "1"
name: docker-build-push

variables:
  app_name: my-app
  docker_registry: ghcr.io/myorg
  docker_tag: ${GIMI_GIT_SHA_SHORT}

secrets:
  DOCKER_PASSWORD:
    from: env

stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "Building application..."
        timeout: 10m

  - name: test
    depends_on: [build]
    steps:
      - name: unit-tests
        type: shell
        run: echo "Running tests..."
        timeout: 5m

  - name: docker
    depends_on: [test]
    steps:
      - name: build-image
        type: docker
        dockerfile: Dockerfile
        image: ${docker_registry}/${app_name}
        tags:
          - ${docker_tag}
          - latest
        build_args:
          PROFILE: release
      - name: push-image
        type: shell
        run: |
          echo ${secrets.DOCKER_PASSWORD} | docker login ghcr.io -u gimi --password-stdin
          docker push ${docker_registry}/${app_name}:${docker_tag}
"#;

const BLUE_GREEN_DEPLOY: &str = r#"version: "1"
name: blue-green-deploy

variables:
  app_name: my-app
  docker_registry: ghcr.io/myorg
  docker_tag: ${GIMI_GIT_SHA_SHORT}

environments:
  staging:
    variables:
      cluster: staging-cluster
      namespace: staging
    requires_approval: false
  prod:
    variables:
      cluster: prod-cluster
      namespace: production
    requires_approval: true

stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "Building ${app_name}..."

  - name: deploy-staging
    depends_on: [build]
    environment: staging
    strategy:
      type: blue-green
      swap_on_success: true
    steps:
      - name: deploy
        type: shell
        run: echo "Deploying to ${namespace} on ${cluster}..."
      - name: smoke-test
        type: shell
        run: echo "Running smoke tests..."

  - name: prod-approval
    depends_on: [deploy-staging]
    type: approval
    approvers:
      message: "${app_name}:${docker_tag} is ready for production. Approve?"
    timeout: 24h

  - name: deploy-prod
    depends_on: [prod-approval]
    environment: prod
    strategy:
      type: blue-green
      swap_on_success: true
    steps:
      - name: deploy
        type: shell
        run: echo "Deploying to ${namespace} on ${cluster}..."
      - name: verify
        type: shell
        run: echo "Verifying production deployment..."
"#;

const DB_MIGRATION: &str = r#"version: "1"
name: db-migration

variables:
  db_host: localhost
  db_port: "5432"
  db_name: app

secrets:
  DB_PASSWORD:
    from: env

stages:
  - name: validate
    steps:
      - name: check-migrations
        type: shell
        run: echo "Validating migration files..."

  - name: backup
    depends_on: [validate]
    steps:
      - name: dump-db
        type: shell
        run: echo "Creating database backup..."
        timeout: 10m

  - name: migrate
    depends_on: [backup]
    on_failure: abort
    steps:
      - name: apply-migrations
        type: shell
        run: echo "Applying migrations to ${db_host}:${db_port}/${db_name}..."
      - name: verify-schema
        type: shell
        run: echo "Verifying schema..."

  - name: notify
    depends_on: [migrate]
    run_on: always
    steps:
      - name: report
        type: shell
        run: echo "Migration ${GIMI_PIPELINE_STATUS}"
"#;
