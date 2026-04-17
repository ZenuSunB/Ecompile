#!/bin/bash

# may need short_names/strash
# short_names: after read bench (sometimes) , before write eqn
# strash: after read bench (sometimes) , before write aiger

# for file in $(find . -name "*.aig"); do
#   base_name=$(basename "$file" .aig)
#   abc -c "read_aiger $file ; write_eqn ${base_name}.eqn"
# done

for file in $(find . -name "*.eqn"); do
  base_name=$(basename "$file" .eqn)
  echo Processing $base_name
  abc -c "read_eqn $file ; strash; write_blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/EPFL/${base_name}.blif"
done