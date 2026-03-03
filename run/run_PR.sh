# b44929f1d813   my_siliconcompiler_image:latest                           "/bin/bash"              4 weeks ago    Up 20 hours                                             sunbin_sc
docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/0/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/0/PR.log

docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/1_if/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/1_if/PR.log


docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/1_resyn2/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/adder/1_resyn2/PR.log




docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/0/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/0/PR.log

docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/1_if/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/1_if/PR.log

docker exec -it sunbin_sc bash -ic "python3 /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_sc.py /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/1_resyn2/" > /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/tmp/iterative_rewrite/works/EPFL/multiplier/1_resyn2/PR.log