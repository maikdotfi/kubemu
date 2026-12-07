Feature: Real Helm charts launched, scaled and torn down, timed on kubemu and kind
  A small manual-tester benchmark: public charts with their own images,
  installed with Helm's defaults, scaled, checked through the API and the
  pods themselves, then removed. scripts/workload-bench.sh runs every step
  below against `kubemu up --executor real` or a kind cluster and times it;
  testing/bench/README.md has the numbers. Each target gets one fresh
  cluster per run; its start and teardown are timed too.

  Scenario: podinfo, a stateless web app, scaled up and down
    Given a running cluster
    When chart "podinfo" is installed as "web" in namespace "web" with "replicaCount=2"
    Then deployment "web-podinfo" in namespace "web" has 2 available replicas
    And service "web-podinfo" in namespace "web" answers "/healthz" on port 9898
    When deployment "web-podinfo" in namespace "web" is scaled to 20
    Then deployment "web-podinfo" in namespace "web" has 20 available replicas
    When deployment "web-podinfo" in namespace "web" is scaled to 1
    Then namespace "web" has 1 pods
    When release "web" in namespace "web" is uninstalled
    Then namespace "web" has 0 pods

  # NATS's config reloader sidecar is off in both scenarios: it needs
  # shareProcessNamespace, which kubemu does not support yet (#53).
  Scenario: NATS with JetStream, a StatefulSet with a volume
    Given a running cluster
    When chart "nats" is installed as "mq" in namespace "mq" with "config.jetstream.enabled=true,reloader.enabled=false"
    Then statefulset "mq-nats" in namespace "mq" has 1 ready replicas
    And a message published to a stream with 1 replicas through "deploy/mq-nats-box" in namespace "mq" is stored
    When namespace "mq" is deleted
    Then namespace "mq" is gone

  # Skipped on kubemu: the peers find each other through the headless
  # Service's publishNotReadyAddresses, which kubemu ignores (#52).
  @kubemu-gap
  Scenario: NATS with JetStream, a three-node cluster
    Given a running cluster
    When chart "nats" is installed as "mq3" in namespace "mq3" with "config.cluster.enabled=true,config.cluster.replicas=3,config.jetstream.enabled=true,reloader.enabled=false"
    Then statefulset "mq3-nats" in namespace "mq3" has 3 ready replicas
    And a message published to a stream with 3 replicas through "deploy/mq3-nats-box" in namespace "mq3" is stored
    When namespace "mq3" is deleted
    Then namespace "mq3" is gone

  Scenario: Ten podinfo releases at once
    Given a running cluster
    When chart "podinfo" is installed 10 times in parallel, each in its own namespace
    Then every one of the 10 podinfo deployments is available
    When the 10 namespaces are deleted
    Then the 10 namespaces are gone
