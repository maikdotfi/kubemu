Feature: The reference app under faults
  The reference app (testing/corpus/reference-app) is PostgREST in front of
  Postgres, served through kubemu's ingress at host app.test. Next to it, a
  control service at host control.test does not use the database.

  Each scenario runs on its own fork of snapshot "base", named after the
  scenario, so `kubemu report --junit` joins the faults that hit the fork
  with the scenario's result. Fault injection is not deterministic
  simulation: the faults a schedule decides are reproducible, the app's
  timing is not, so scenarios assert what holds under any interleaving.

  Background:
    Given the reference app and the control service are installed in snapshot "base"
    And the scenario runs on a fork of snapshot "base"
    And the app serves the greeting

  # Issue #7. Postgres sits behind a headless Service, pod to pod, which
  # kubemu does not fault (ADR 0034), so the database is made unavailable
  # by killing its pod.
  Scenario: Database unavailable
    Given the note "written before the fault" is saved through the app
    When this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 7
      scripted:
        - {at: 1s, fault: pod-kill, target: {namespace: default, name: ref-db-0}}
        - {at: 6s, fault: pod-kill, target: {namespace: default, name: ref-db-0}}
      """
    Then the app eventually fails while the control service keeps answering
    And the app eventually serves the greeting again
    And the note "written before the fault" is still there
    And the fault log shows "pod-kill" at point "pod" for "default/ref-db-0"
    And replaying the fault log on a new fork of snapshot "base" takes the same decisions and the app serves the greeting again

  Scenario: Flaky ingress
    When this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 11
      generators:
        - fault: connection-reset
          target: {host: app.test}
          probability: 0.3
        - fault: latency
          target: {host: app.test}
          delay: [50ms, 300ms]
          probability: 0.3
      """
    Then a client that retries reads the greeting 20 times
    And the fault log shows "connection-reset" at point "ingress" for "app.test"
    And the fault log shows "latency" at point "ingress" for "app.test"

  Scenario: Database name does not resolve
    When this fault schedule is applied:
      """yaml
      apiVersion: kubemu.dev/v1alpha1
      kind: FaultSchedule
      seed: 5
      generators:
        - fault: dns
          target: {name: "ref-db.*"}
          answer: servfail
          probability: 1
          window: {after: 0s, for: 25s}
      scripted:
        # PostgREST reconnects, and must look the database up again.
        - {at: 1s, fault: pod-kill, target: {namespace: default, name: ref-db-0}}
      """
    Then the app eventually fails while the control service keeps answering
    And the app eventually serves the greeting again
    And the fault log shows "dns servfail" at point "dns" for "ref-db.default.svc.cluster.local A"

  # ADR 0039: as on kind without metrics-server, an HPA keeps its target
  # within its bounds and never scales on load.
  Scenario: The control service is kept within its autoscaler's bounds
    When the control service gets an autoscaler with 2 to 3 replicas
    Then the control service eventually runs 2 ready replicas
    When the control service is scaled to 5 replicas
    Then the control service eventually runs 3 ready replicas
    And the control service still answers

  # ADR 0040: the chart's HTTPRoute (value httpRoute.enabled), reached
  # through a Gateway of kubemu's class on the ingress port, which then
  # serves app.test instead of the chart's Ingress.
  Scenario: The app is served through a Gateway
    Given Gateway API's standard bundle is applied
    And a Gateway "gateway" of class "kubemu" listens for HTTP
    When the chart is upgraded with "httpRoute.enabled=true"
    Then the app serves the greeting through route "default/ref/0" of listener "default/gateway/http"
    And the control service still answers
