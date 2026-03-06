# Simulation-Guided Approximate Logic Synthesis Under the Maximum Error Constraint

This is an approximate logic synthesis flow that automatically generates approximate circuits under a user-specified maximum error constraint. Using maximum error constraints ensures that every computation remains within safe bounds, preserving overall quality and reliability. 

For more details, you can refer to the following paper:
[Chang Meng, Weikang Qian, and Giovanni De Micheli, "*Simulation-Guided Approximate Logic Synthesis Under the Maximum Error Constraint*," in IEEE Transactions on Computer-Aided Design of Integrated Circuits and Systems (TCAD), 2026.](https://ieeexplore.ieee.org/document/11354520)

## Dependencies 

- Reference environment, **Ubuntu 20.04 LTS** with the following tools and libraries:

  - Tools: gcc 10.3.0 & g++ 10.3.0 & [cmake](https://cmake.org/) 3.16.3

    You can install these tools with the following command:

    ```shell
    sudo apt install gcc-10
    sudo apt install g++-10
    sudo apt install cmake
    ```

    You also need to check whether the default versions of gcc and g++ are 10.3.0:

    ```shell
    gcc --version
    g++ --version
    ```

    If the default versions of gcc and g++ are not 10.3.0, please change them to 10.3.0.

  - Libraries: [libboost](https://www.boost.org/) 1.74.0, libreadline 8.0-4

    You can install these libraries with the following command:

    ```shell
    sudo apt install libboost1.74-all-dev
    sudo apt install libreadline-dev
    ```

  - Other tool: yosys

    ```shell
    sudo apt install yosys
    ```

    Note that an old version of yosys will be installed using this command. The latest version of yosys might be incompatible with the ResubALS project.

## Download

This project contains two submodules: 
1) open-source logic synthesis and verification tool *abc*
and 2) open-source SAT solver *cryptominisat*

To download the project:

```shell
git clone --recursive https://github.com/changmg/ResubALS.git
```

**Please do add the parameter "--recursive", or the submodule will not be downloaded**

## Build

- To build, go to the root directory of the project, and then execute:

```shell
mkdir build
cd build
cmake -DCMAKE_BUILD_TYPE=Release ..
make -j8
cd ..
```

If you compile successfully, you will obtain the following executable program:

als.out

- To clean up, go to the root directory of the project, and then execute:

```
rm -rf build
```

## Run

To seek help, you can run:

```shell
./als.out -h
```

You will get the following instructions:
```
usage: ./als.out --accCirc=string [options] ... 
options:
  -i, --accCirc          path to accurate circuit (string)
  -l, --standCellLib     path to standard cell library (string [=./input/standard-cell/nangate_45nm_typ.lib])
  -o, --outpPath         path to approximate circuits (string [=./tmp/])
  -m, --metrType         error metric type: MAXED, MAXHD (string [=MAXED])
  -s, --seed             seed (unsigned int [=199608224])
  -f, --nFrame           #simulation patterns for maximum error estimation (parameter M in the TCAD paper) (int [=8192])
      --nFrameSmall      #simulation patterns for rough maximum error estimation (parameter M_{small} in the TCAD paper) (int [=1024])
  -k, --topKLacs         keep top-K LACs for SAT-based error checking (int [=100])
  -u, --fUseMecals1_0    use MECALS 1.0 (DATE'23 version) (int [=0])
      --fFastFlow        use fast flow for EPFL large benchmarks (int [=0])
  -p, --exactPBDPerc     proportion of exact PBD (only used in MECALS 1.0) (double [=1])
  -e, --errUppBound      upper bound of maximum error (long [=64])
  -h, --help             print this message
```

**Example command 1**

```shell
./als.out -i ./input/benchmark/sop/bacs/mult16.blif -o ./tmp -m MAXED -f 8192 --nFrameSmall 1024 -k 100 -e 9
```


```shell
./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/EPFL/adder.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 10
```

```shell

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c880.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 2 

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1355.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 3

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1908.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 2

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c2670.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 14

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c3540.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 2

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c5315.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 1

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c6288.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 6

./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c7552.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 10


/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c880.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c880/c880_MAXHD2_final.blif 1000000
/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c880.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c880/c880_MAXHD5_final.blif 1000000

/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1355.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c1355/c1355_MAXHD3_final.blif 1000000
/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1355.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c1355/c1355_MAXHD6_final.blif 1000000

/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1908.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c1908/c1908_MAXHD2_final.blif 1000000
/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c1908.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c1908/c1908_MAXHD5_final.blif 1000000

/data1/home/sunbin/workspace/E-Graph-Syn/ALS/VECBEE/SASIMI-VECBEE/calc_error_metrics  /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/ISCAS85/c3540.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/c3540/c3540_MAXHD14_final.blif 1000000
```


In this example, 

- The original circuit is "./input/benchmark/sop/bacs/mult16.blif"
- The stand cell library is the default one: "./input/standard-cell/nangate_45nm_typ.lib"
- The approximate circuits and intermediate miter circuits for maximum error checking will be outputed to "./tmp/"
- The error metric is maximum error distance (MAXED)
- The number of simulation patterns for fast maximum error checking are set as 8192 and 1024 (please refer to the $M$ and $M_{small}$ parameters in the paper)
- The top K local approximate changes considered in each iteration is 100 (please refer to the $K$ parameter in the paper)
- The error upper bound is 9

After run the command, it's expected to obtain the following output at the end, which are the information of the final approximate circuit:

```shell
.............
WireLoad = "none"  Gates =   1505 ( 12.1 %)   Cap =  3.6 ff (  0.0 %)   Area =     1394.64 ( 99.8 %)   Delay =  1943.20 ps  (  4.7 %) 
```

In Table I of our paper, the area and delay of mult16 are 1418.8 $\mu m^2$ and 1981.5 ps.
Thus, the above output corresponds to the experimental results of mult16 in Table II of our paper (Our area ratio = 1394.64/1418.8 = 98.3\% and our delay ratio 1943.2/1981.5 = 98.1\%).




./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/input/benchmark/sop/iscas/c1908.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 5



./als.out -i /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/input/benchmark/sop/iscas/c2670.blif -l /data1/home/sunbin/workspace/E-Graph-Syn/ALS/pdk/asap7sc7p5t_RVT_TT_nldm.lib -o ./tmp -m MAXHD -f 8192 --nFrameSmall 1024 -k 100 -e 5


 bash /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_search_error_bound.sh /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/EPFL/adder.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/adder/adder_MAXED7600_final.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/adder/

bash /data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/run/run_search_error_bound.sh /data1/home/sunbin/workspace/E-Graph-Syn/ALS/benchmark/bacs/mult16.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/mult16/mult16_MAXED9_final.blif /data1/home/sunbin/workspace/E-Graph-Syn/ALS/SimALS-MaxError/tmp/mult16/