#!/bin/bash
RED="\e[31m"
GREEN="\e[32m"
YELLOW="\e[1;33m"
RESET="\e[0m"

# Utility function for creating directories if they do not exist
ensure_dir() {
    if [ ! -d "$1" ]; then
        mkdir -p "$1" || { echo -e "${RED}Failed to create directory $1${RESET}"; exit 1; }
    fi
}

# Utility function for changing directories safely
change_dir() {
    cd "$1" || { echo -e "${RED}Failed to change directory to $1${RESET}"; exit 1; }
}

# Utility function for copying files safely
copy_file() {
    cp "$1" "$2" || { echo -e "${RED}Failed to copy $1 to $2${RESET}"; exit 1; }
}

# Utility function to execute a command and handle failure
execute_command() {
    eval "$1" || { echo -e "${RED}Failed to execute command: $1${RESET}"; exit 1; }
}

# Function to set up required directories
setup_directories() {
    local work_dir=${1} 
    echo -e "${GREEN}Setting up required directories in $work_dir...${RESET}"  
    ensure_dir "$work_dir/e-rewriter"
    ensure_dir "$work_dir/e-rewriter/rewritten_circuit"
    ensure_dir "$work_dir/e-rewriter/random_graph"
    ensure_dir "$work_dir/extraction-gym"
    ensure_dir "$work_dir/extraction-gym/input"
    ensure_dir "$work_dir/extraction-gym/out_dag_json"
    ensure_dir "$work_dir/extraction-gym/out_json"
    ensure_dir "$work_dir/extraction-gym/output_log"
    ensure_dir "$work_dir/extraction-gym/random_out_dag_json/"
    ensure_dir "$work_dir/abc"

    # ensure_dir "$work_dir/process_json/input_saturacted_egraph"
    # ensure_dir "$work_dir/process_json/input_extracted_egraph"
    # ensure_dir "$work_dir/process_json/out_process_dag_result"
    echo -e "${GREEN}Setup complete.${RESET}\n"
}

# Function to get user input
get_user_input() {
    read -p "Enter the number of iteration times (optional, default: 1): " iteration_times
    iteration_times=${iteration_times:-30}

    read -p "Enter the cost function for extraction-gym (optional, could be 'area' or 'delay', default: 'area'): " cost_function
    cost_function=${cost_function:-"area"}

    read -p "Enter the extraction pattern for e-rewriter (optional, could be 'faster-bottom-up' or 'random-based-faster-bottom-up', default: 'faster-bottom-up'): " pattern
    pattern=${pattern:-"faster-bottom-up"}

    # if pattern is provided with *random*
    if [[ "$pattern" == *"random"* ]]; then
        read -p "Enter the number of samplings for random pattern (optional, default: 10): " num_samplings
        num_samplings=${num_samplings:-30}

        read -p "Enter the probability of randomization (optional, default: 0.5): " prob_randomization
        prob_randomization=${prob_randomization:-0.1}
    fi

    # if cost_function is 'area', replace it with 'node_sum_cost', if it is 'delay', replace it with 'node_depth_cost'
    if [ "$cost_function" == "area" ]; then
        cost_function="node_sum_cost"
    elif [ "$cost_function" == "delay" ]; then
        cost_function="node_depth_cost"
    fi
}

# Function to rewrite the circuit
rewrite_circuit() {
    local work_dir=$1  # 添加work_dir参数  
    echo -e "${YELLOW}<-----------------------------Process 1: Rewrite the Circuit----------------------------->${RESET}"
    home_dir=${1}/e-rewriter

    # ------------------------------------------------first optimize circuit0_opt.eqn using abc with st, dch, ps, map three times begin
    execute_command "$abc_old_cmd -c \"read_eqn $home_dir/circuit0.eqn; write_eqn $home_dir/circuit0_opt.eqn\""

    # alan
    #execute_command "./abc -c \"read_lib ${lib_file};read_eqn circuit0_opt.eqn;if -K 6 -g -C 8;  strash; dch;ps;  map ;topo;  upsize; dnsize; stime;st;dch;ps;  map ;topo;  upsize; dnsize; stime;st;dch;ps;  map ;topo;  upsize; dnsize; stime; st;write_eqn circuit0_opt.eqn\"" 

    # execute_command "$abc_old_cmd -c \"read_lib ${lib_file};read_eqn $home_dir/circuit0.eqn;if -K 6 -g -C 8;  strash; dch;ps;  map ;st;dch;ps;  map ;st;dch;ps;  st;write_eqn $home_dir/circuit0_opt.eqn\"" 
 
    # lazyman
    #execute_command "./abc -c \"read_eqn circuit0_opt.eqn; recadd3_opt ; write_eqn circuit0_opt.eqn\"" 

    # baseline
    #execute_command "./abc -c \"read_eqn circuit0_opt.eqn; st; write_eqn circuit0_opt.eqn\""
    # ------------------------------------------------first optimize circuit0_opt.eqn using abc with st, dch, ps, map three times endin

    start_time_process_rw=$(date +%s.%N)
    # -------------------------------------------------run e-rewriter begin
    execute_command "$feature_cmd $home_dir/circuit0_opt.eqn $iteration_times $home_dir"
    copy_file "$home_dir/rewritten_circuit/rewritten_egraph_with_weight_cost_serd.json" "$work_dir/extraction-gym/input/"
    # -------------------------------------------------run e-rewriter endin
    end_time_process_rw=$(date +%s.%N)
    runtime_process_rw=$(echo "$end_time_process_rw - $start_time_process_rw" | bc)
    echo -e "${GREEN}Process 1 - Rewrite circuit completed.${RESET}"
}

# Function to extract the DAG

extract_dag() {
    local work_dir=${1}  # 添加work_dir参数  
    echo -e "${YELLOW}<-----------------------------Process 2: Extract DAG------------------------------>${RESET}"
    start_time_process_extract=$(date +%s.%N)
    echo -e "${YELLOW}Running extraction gym...${RESET}"
    # Creating the output directory if it doesn't exist
    home_dir=${1}/extraction-gym
    OUTPUT_DIR="${home_dir}/output_log"
    ext=${pattern}
    data="${home_dir}/input/rewritten_egraph_with_weight_cost_serd.json"
    base_name=$(basename "${data}" .json)
    out_file="${OUTPUT_DIR}/log-${base_name}-${ext}.json"

    echo "Running extractor for ${data} with ${ext}"
    if [[ "$pattern" == *"random"* ]]; then
        echo "Command: ${extraction_gym_cmd} \"${data}\" --cost-function=\"${cost_function}\" --extractor=\"${pattern}\" --out=\"${out_file}\" --num-samples=\"${num_samplings}\" --random-prob=\"${prob_randomization}\" --work-dir=\"${home_dir}\" --total-iters=\"${ann_iter_num}\""
        ${extraction_gym_cmd} "${data}" --cost-function="${cost_function}" --extractor="${pattern}" --out="${out_file}" --num-samples="${num_samplings}" --random-prob="${prob_randomization}" --work-dir="${home_dir}" --total-iters="${ann_iter_num}"
    else
        echo "Command: ${extraction_gym_cmd} \"${data}\" --cost-function=\"${cost_function}\" --extractor=\"${pattern}\" --out=\"${out_file}\" --work-dir=\"${home_dir}\" --total-iters=\"${ann_iter_num}\""
        ${extraction_gym_cmd} "${data}" --cost-function="${cost_function}" --extractor="${pattern}" --out="${out_file}" --work-dir="${home_dir}" --total-iters="${ann_iter_num}"
    fi

    end_time_process_extract=$(date +%s.%N)
    runtime_process_extract=$(echo "$end_time_process_extract - $start_time_process_extract" | bc)
    echo -e "${GREEN}Process 2 - Extract DAG completed.${RESET}"
}


# Function to process JSON
process_json() {
    echo -e "${YELLOW}<-----------------------------Process 3: Process JSON----------------------------->${RESET}"
    start_time_process_process_json=$(date +%s.%N)

    copy_file "extraction-gym/input/rewritten_egraph_with_weight_cost_serd.json" "process_json/input_saturacted_egraph/"

    if [[ "$pattern" == *"random"* ]]; then
        for file in extraction-gym/random_out_dag_json/*; do
            copy_file "$file" "process_json/input_extracted_egraph/"
        done
        change_dir "process_json/"
        input_saturacted_egraph_path="input_saturacted_egraph/rewritten_egraph_with_weight_cost_serd.json"
        
        # Parallel execution of process_json for each extracted egraph
        ls input_extracted_egraph/* | parallel --eta "target/release/process_json -s ${input_saturacted_egraph_path} -e {} -o out_process_dag_result/{/} -g"
        
        change_dir ".."

        echo -e "${YELLOW}Copying rewritten and extracted egraph files ... Prepare graph for Equation conversion.${RESET}"
        for file in process_json/out_process_dag_result/*; do
            copy_file "$file" "graph2eqn/${file##*/}"
        done
    else
        copy_file "extraction-gym/out_dag_json/rewritten_egraph_with_weight_cost_serd_${pattern}.json" "process_json/input_extracted_egraph/"
        change_dir "process_json/"

        input_saturacted_egraph_path="input_saturacted_egraph/rewritten_egraph_with_weight_cost_serd.json"
        input_extracted_egraph_path="input_extracted_egraph/rewritten_egraph_with_weight_cost_serd_${pattern}.json"
        output_path="out_process_dag_result/rewritten_egraph_with_weight_cost_serd_${pattern}.json"

        execute_command "target/release/process_json -s ${input_saturacted_egraph_path} -e ${input_extracted_egraph_path} -o ${output_path} -g"
        change_dir ".."

        echo -e "${YELLOW}Copying rewritten and extracted egraph files ... Prepare graph for Equation conversion.${RESET}"
        copy_file "process_json/out_process_dag_result/rewritten_egraph_with_weight_cost_serd_${pattern}.json" "graph2eqn/result.json"
    fi

    end_time_process_process_json=$(date +%s.%N)
    runtime_process_process_json=$(echo "$end_time_process_process_json - $start_time_process_process_json" | bc)
    echo -e "${GREEN}Process 3 - Extract DAG and Process JSON completed.${RESET}"
}

# Function to convert graph to equation
graph_to_equation() {
    echo -e "${YELLOW}<-----------------------------Process 4: Graph to Equation ----------------------------------------------->${RESET}"
    start_time_process_graph2eqn=$(date +%s.%N)
    change_dir "graph2eqn/"
    
    if [[ "$pattern" == *"random"* ]]; then
        # Parallel execution of graph2eqn for each JSON file
        ls ./*.json | parallel --eta 'target/release/graph2eqn {} circuit_opt_{/}.eqn'
        #ls ./*.json | parallel --eta 'echo {/} | sed "s/[^0-9]*\([0-9]\+\).*/\1/" | xargs -I{} target/release/graph2eqn {1} circuit_opt_{}.eqn' ::: {} 
        
        # Rename circuit0.eqn to circuit0_{i}.eqn and copy to abc directory
        #ls ./*.json | parallel --eta 'index=$(echo "{}" | grep -oP "(?<=_)\d+(?=\.json)"); mv "circuit0.eqn" "circuit0_$index.eqn"; copy_file "circuit0_$index.eqn" "../abc/opt_$index.eqn"'
        
        # Copy optimized circuits to abc directory
        for file in ./*.eqn; do
            index=$(echo "$file" | awk -F'[_.]' '{print $(NF-2)}' )
            copy_file "$file" "../abc_old/opt_$index.eqn"
        done

        change_dir ".."
    else
        execute_command "target/release/graph2eqn result.json circuit0.eqn"
        change_dir ".."
        copy_file "graph2eqn/circuit0.eqn" "abc/opt.eqn"
    fi
    
    end_time_process_graph2eqn=$(date +%s.%N)
    runtime_process_graph2eqn=$(echo "$end_time_process_graph2eqn - $start_time_process_graph2eqn" | bc)
    echo -e "${GREEN}Process 4 - Graph to Equation completed.${RESET}"
}

# Function to run ABC on the original and optimized circuit
run_abc() {
    local work_dir=${1}  # 添加work_dir参数  
    echo -e "${YELLOW}<------------------------------Process 5: Run ABC on the original and optimized circuit, and conduct equivalent checking------------------->${RESET}"
    home_dir="${work_dir}/abc"
    copy_file "${work_dir}/e-rewriter/circuit0.eqn" "${home_dir}/ori.eqn"
    set -- "${work_dir}/extraction-gym/tmp_"*.v
    [ "$#" -eq 0 ] && { echo "No tmp_*.v found"; exit 1; }
    cp -- "$1" ${home_dir}/output.v
    start_time_process_abc_original_cir=$(date +%s.%N)
  
    execute_command "$abc_old_cmd -c \"read_eqn ${home_dir}/ori.eqn;  if -K 6 -g -C 8; read_lib ${lib_file}; st;dch;ps;map;st;  st;dch;ps;map;st; dch;ps;map;st;dch;ps;  map ;topo;  upsize; dnsize; stime;\"" 

    echo -e "${YELLOW}<------------------------------The result after SA-delay tuning  ------------------>${RESET}"
    execute_command "$abc_old_cmd -c \" read_lib ${lib_file};read -m ${home_dir}/output.v;stime\"" 

    end_time_process_abc_original_cir=$(date +%s.%N)
    runtime_process_abc_original_cir=$(echo "$end_time_process_abc_original_cir - $start_time_process_abc_original_cir" | bc)

    echo -e "${GREEN}Process 5 - Run ABC on the original and optimized circuit completed.${RESET}"
}

# Function to compare original and optimized circuit
compare_circuits() {
    echo -e "${YELLOW}<-----------------------------Final Step: Comparing Original and Optimized Circuit----------------------------->${RESET}"

    execute_command "$abc_old_cmd -c \"read_lib ${lib_file};read -m ${home_dir}/output.v;st;cec ${home_dir}/ori.eqn\""

    change_dir ".."
}

# Function to report total runtime
report_runtime() {
    echo -e "${GREEN}All processes completed successfully.${RESET}"

    echo -e "${GREEN}Rewrite circuit completed in ${RED}$runtime_process_rw${GREEN} seconds.${RESET}"
    echo -e "${GREEN}Extract DAG completed in ${RED}$runtime_process_extract${GREEN} seconds.${RESET}"
    echo -e "${GREEN}Total runtime: ${RED}$(echo "scale=2; $runtime_process_rw + $runtime_process_extract" | bc)${GREEN} seconds.${RESET}"
    echo -e "${GREEN}Run ABC on the original sop balancing flow completed in ${RED}$runtime_process_abc_original_cir${GREEN} seconds.${RESET}"

}

# 从命令行--work_dir获取work_dir参数，默认当前目录 
work_dir=${1}    
# 从命令行--target_eqn获取target_eqn参数，默认指定电路
target_eqn=${2:-"/data1/home/sunbin/workspace/E-Graph-Syn/E-Syn-2/converted_circuit_strash/EPFL/multiplier.eqn"}
# 从命令行--ann_iter_num获取ann_iter_num参数，表示模拟退火的迭代次数，默认6
ann_iter_num=${3:-30}

echo -e "${YELLOW}Using work directory: ${work_dir}${RESET}"
echo -e "${YELLOW}Using target eqn file: ${target_eqn}${RESET}"

# Main script
lib_file="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/asap7_clean.lib"
feature_cmd="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/e-rewriter/target/release/e-rewriter"
extraction_gym_cmd="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/extraction-gym/target/release/extraction-gym"
abc_old_cmd="/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/E-Syn-2-SA/abc_old/abc"


echo -e "${YELLOW}Using feature label: ${feature}${RESET}"
setup_directories "$work_dir"
copy_file "$target_eqn" "$work_dir/e-rewriter/circuit0.eqn"
get_user_input 

rewrite_circuit "$work_dir"  # eqn2egraph, rewrite
extract_dag "$work_dir"   # extract from saturated egraph, extract dag
# run_abc "$work_dir"  
# compare_circuits "$work_dir"    # logic equivalence check
# report_runtime # report runtime