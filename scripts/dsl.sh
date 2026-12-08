#!/usr/bin/bash

set -Eeuo pipefail

DEFAULT_PROJECTS=("dev")

print_section() {
  local title="$1"

  echo
  echo "============================================================"
  echo "$title"
  echo "============================================================"
}

format_swarm_ps() {
  awk -F'|' '

  NR == 1 {
    print
    next
  }

  {
    if ($1 == prev_name) {
      name = "\\_ " $1
    } else {
      name = $1
    }

    print name "|" $2 "|" $3 "|" $4 "|" $5

    prev_name = $1
  }

  ' | column -t -s '|'
}

show_service_replicas() {

  print_section "Replicas ... Name"

  docker service ls \
    --format '{{.Replicas}}\t{{.Name}}'
}

show_project_stack_status() {

  for project in "${DEFAULT_PROJECTS[@]}"; do

    print_section "PROJECT: ags-${project}"

    (
      echo "NAME|NODE|DESIRED STATE|CURRENT STATE|ERROR"

      docker stack ps "ags-${project}-app" \
        --no-trunc \
        --format '{{.Name}}|{{.Node}}|{{.DesiredState}}|{{.CurrentState}}|{{.Error}}' \
        2>/dev/null

      docker stack ps "ags-${project}-db" \
        --no-trunc \
        --format '{{.Name}}|{{.Node}}|{{.DesiredState}}|{{.CurrentState}}|{{.Error}}' \
        2>/dev/null

    ) | format_swarm_ps

  done
}

show_service_ps() {

  print_section "Service ls/ps"

  (
    echo "NAME|NODE|DESIRED STATE|CURRENT STATE|ERROR"

    docker service ls -q \
      | xargs -r -I {} docker service ps {} \
          --no-trunc \
          --format '{{.Name}}|{{.Node}}|{{.DesiredState}}|{{.CurrentState}}|{{.Error}}'

  ) | format_swarm_ps
}

show_stack_ps() {

  print_section "Stack ls/ps"

  (
    echo "NAME|NODE|DESIRED STATE|CURRENT STATE|ERROR"

    docker stack ls --format '{{.Name}}' \
      | xargs -r -I {} docker stack ps {} \
          --no-trunc \
          --format '{{.Name}}|{{.Node}}|{{.DesiredState}}|{{.CurrentState}}|{{.Error}}'

  ) | format_swarm_ps
}

show_all_node_containers() {

  print_section "docker ps in all nodes"

  local current_host

  current_host=$(docker info --format '{{.Name}}')

  (
    echo "NODE|NAME|STATUS|IMAGE"

    for node in $(docker node ls --format '{{.Hostname}}'); do
      if [[ "$node" == "$current_host" ]]; then

        docker ps -a \
          --format "$node|{{.Names}}|{{.Status}}|{{.Image}}"

      else

        ssh "$node" \
          "docker ps -a --format '$node|{{.Names}}|{{.Status}}|{{.Image}}'"

      fi

    done

  ) | column -t -s '|'
}

main() {

  show_service_replicas
  show_project_stack_status

#  show_service_ps
  #show_stack_ps

  show_all_node_containers
}

main "$@"
