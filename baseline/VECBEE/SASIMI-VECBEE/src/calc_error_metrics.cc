/**
 * @file calc_error_metrics.cc
 * @brief Standalone utility to compare two BLIF circuits and calculate error metrics.
 * Modified to support partial PI matching (Alignment).
 */

#include <iostream>
#include <fstream>
#include <sstream>
#include <vector>
#include <string>
#include <cmath>
#include <cassert>
#include <limits>
#include <algorithm>
#include <iomanip>
#include <map>
#include <set> // [Added] needed for alignment

// ABC Headers
#include "base/abc/abc.h"
#include "base/main/main.h"
#include "base/cmd/cmd.h"

// Project Headers
#include "simulator.h" 

// Boost Multiprecision
#include <boost/multiprecision/cpp_dec_float.hpp>
#include <boost/multiprecision/cpp_int.hpp>

using namespace std;
using namespace boost::multiprecision;

// 使用 100 位精度的浮点数
using BigFloat = cpp_dec_float_100;

// =================================================================================
// 全局配置与工具函数
// =================================================================================
map<string, BigFloat> g_PoWeights;
bool g_CalculateED = false; 
string patternFile = "";

BigFloat ParseWeight(const string& valStr) {
    if (valStr.find("2^") == 0) {
        try {
            string powStr = valStr.substr(2);
            int power = stoi(powStr);
            return pow(BigFloat(2), power);
        } catch (...) { return 0; }
    }
    try { return BigFloat(valStr); } catch (...) { return 0; }
}

bool LoadPoConfig(const string& filename) {
    ifstream infile(filename);
    if (!infile.good()) {
        cout << ">> [Info] No poconfig provided or file not found. Will use default PO weights (2^idx by name order)." << endl;
        return false;
    }
    cout << ">> Loading PO Config from: " << filename << endl;
    string line;
    int loadedCount = 0;
    while (getline(infile, line)) {
        if (line.empty()) continue;
        stringstream ss(line);
        string key, val;
        ss >> key;
        if (key.empty() || key[0] == '#' || key == "TYPE") continue;
        if (ss >> val) {
            g_PoWeights[key] = ParseWeight(val);
            loadedCount++;
        }
    }
    if (loadedCount > 0) {
        cout << ">> Loaded weights for " << loadedCount << " POs." << endl;
        return true;
    }
    return false;
}

static void BuildDefaultPoWeightsBySortedPos(Abc_Ntk_t* pNtkOri)
{
    g_PoWeights.clear();

    int i;
    Abc_Obj_t* pPo;
    Abc_NtkForEachPo(pNtkOri, pPo, i) {
        string name = Abc_ObjName(pPo);
        // weight = 2^i
        g_PoWeights[name] = pow(BigFloat(2), i);
    }

    cout << ">> [Info] No poconfig. Using default PO weights by lexicographic order: "
         << "PO[i] -> 2^i, i=0.." << (Abc_NtkPoNum(pNtkOri) - 1) << endl;
}

BigFloat Bits_To_Real(const vector<int>& bits, const vector<string>& poNames) {
    BigFloat val = 0;
    for (size_t i = 0; i < bits.size(); ++i) {
        if (bits[i]) {
            if (g_PoWeights.count(poNames[i])) {
                val += g_PoWeights[poNames[i]];
            }
        }
    }
    return val;
}

// ---------------------------------------------------------------------------------
// 排序与 ABC 辅助函数
// ---------------------------------------------------------------------------------
static int HasDigit(const char *s)
{
    const unsigned char *p = (const unsigned char *)(s ? s : "");
    while (*p)
    {
        if (isdigit(*p))
            return 1;
        p++;
    }
    return 0;
}

static int CompareNaturalStr(const char *s1, const char *s2)
{
    const unsigned char *p1 = (const unsigned char *)(s1 ? s1 : "");
    const unsigned char *p2 = (const unsigned char *)(s2 ? s2 : "");

    while (*p1 || *p2)
    {
        if (isdigit(*p1) && isdigit(*p2))
        {
            unsigned long v1 = 0, v2 = 0;

            while (*p1 == '0') p1++;
            while (*p2 == '0') p2++;

            while (isdigit(*p1))
            {
                v1 = v1 * 10 + (*p1 - '0');
                if (v1 > INT_MAX) v1 = INT_MAX;
                p1++;
            }
            while (isdigit(*p2))
            {
                v2 = v2 * 10 + (*p2 - '0');
                if (v2 > INT_MAX) v2 = INT_MAX;
                p2++;
            }

            if (v1 < v2) return -1;
            if (v1 > v2) return 1;
            continue;
        }

        if (*p1 < *p2) return -1;
        if (*p1 > *p2) return 1;

        if (*p1) p1++;
        if (*p2) p2++;
    }
    return 0;
}

int CompareAbcObjByNameNatural(const void *p1, const void *p2)
{
    Abc_Obj_t *o1 = *(Abc_Obj_t **)p1;
    Abc_Obj_t *o2 = *(Abc_Obj_t **)p2;
    const char *s1 = o1 ? Abc_ObjName(o1) : "";
    const char *s2 = o2 ? Abc_ObjName(o2) : "";

    int hasNum1 = HasDigit(s1);
    int hasNum2 = HasDigit(s2);

    /* 有数字的排前面；没数字的排后面 */
    if (hasNum1 != hasNum2)
        return hasNum2 - hasNum1;

    /* 都有数字：自然排序 */
    if (hasNum1 && hasNum2)
        return CompareNaturalStr(s1, s2);

    /* 都没有数字：普通字典序 */
    return strcmp(s1, s2);
}

void SortPisPosByName(Abc_Ntk_t * pNtk) {
    if (pNtk->vPis && Vec_PtrSize(pNtk->vPis) > 0)
        qsort(Vec_PtrArray(pNtk->vPis), Vec_PtrSize(pNtk->vPis), sizeof(void *), CompareAbcObjByNameNatural);
    if (pNtk->vPos && Vec_PtrSize(pNtk->vPos) > 0)
        qsort(Vec_PtrArray(pNtk->vPos), Vec_PtrSize(pNtk->vPos), sizeof(void *), CompareAbcObjByNameNatural);
    // test, 打印排序后的 PI 和 PO 名称
    cout << "Sorted PIs:" << endl;
    Abc_Obj_t* pObj;
    int i;
    Abc_NtkForEachPi(pNtk, pObj, i) {
        cout << Abc_ObjName(pObj) << " ";
    }       
    cout << endl;
    cout << "Sorted POs:" << endl;
    Abc_NtkForEachPo(pNtk, pObj, i) {
        cout << Abc_ObjName(pObj) << " ";
    }   
    cout << endl;
}

// [Modified] PI 单向对齐：以 Ori 为标准，补齐 App 中缺失的 PI
void AlignAppPisToOri(Abc_Ntk_t* pNtkOri, Abc_Ntk_t* pNtkApp) {
    Abc_Obj_t* pObjOri;
    int i;
    int addedCount = 0;

    // 1. 遍历 Ori 的所有 PI
    Abc_NtkForEachPi(pNtkOri, pObjOri, i) {
        char* name = Abc_ObjName(pObjOri);
        
        // 2. 在 App 中查找是否存在同名 PI
        Abc_Obj_t* pObjApp = Abc_NtkFindCi(pNtkApp, name);
        
        if (pObjApp == NULL) {
            // 3. 如果 App 缺少该 PI，创建一个 Dummy 输入
            Abc_Obj_t* pNewPi = Abc_NtkCreatePi(pNtkApp);
            Abc_ObjAssignName(pNewPi, (char*)name, NULL);
            addedCount++;
            // cout << ">> [Align] App is missing '" << name << "'. Added dummy PI." << endl;
        }
    }

    if (addedCount > 0) {
        cout << ">> [Align] Added " << addedCount << " dummy PIs to App network to match Ori." << endl;
    }

    // 4. 重新排序 App 的 PI，使其顺序与 Ori 严格一致 (前提是 Ori 已经排过序)
    SortPisPosByName(pNtkApp);
}

int GetBitValue(Simulator_t* pSim, int objId, int blockId, int bitId) {
    return (pSim->GetValue(objId, blockId) >> bitId) & 1;
}

Abc_Ntk_t* LoadNetwork(Abc_Frame_t* pAbc, const string& filename) {
    string cmd = "read_blif " + filename;
    Cmd_CommandExecute(pAbc, cmd.c_str());
    return Abc_NtkDup(Abc_FrameReadNtk(pAbc));
}

// =================================================================================
// 辅助函数：读取 Pattern 文件
// =================================================================================
vector<vector<int>> LoadPatterns(const string& filename, int targetPiNum) {
    vector<vector<int>> patterns;
    ifstream infile(filename);
    if (!infile.good()) {
        cerr << "Error: Cannot open pattern file: " << filename << endl;
        return patterns;
    }
    
    string line;
    while (getline(infile, line)) {
        line.erase(0, line.find_first_not_of(" \t\r\n"));
        line.erase(line.find_last_not_of(" \t\r\n") + 1);
        
        if (line.empty() || line[0] == '#') continue;
        
        // [Modified] 如果文件中的 Pattern 长度小于网络 PI 数（因为补齐了 Dummy），
        // 我们用 0 补齐，或者只读取前 N 位。
        // 为了稳健，我们读取尽可能多的位，如果不够则补0
        
        vector<int> pat(targetPiNum, 0); // 默认全0
        bool valid = true;
        int bitsInLine = 0;

        for (char c : line) {
            if (c == '1') {
                if (bitsInLine < targetPiNum) pat[bitsInLine] = 1;
                bitsInLine++;
            }
            else if (c == '0') {
                if (bitsInLine < targetPiNum) pat[bitsInLine] = 0;
                bitsInLine++;
            }
            else if (isspace(c)) continue;
            else { valid = false; break; }
        }
        
        if (bitsInLine != targetPiNum) {
            // 可选：打印警告，这里静默处理，假设 Pattern 对应的是原始有效 PI
        }

        if (valid) {
            patterns.push_back(pat);
        }
    }
    
    cout << ">> Loaded " << patterns.size() << " external patterns." << endl;
    return patterns;
}

// =================================================================================
// Main Logic
// =================================================================================
int main(int argc, char* argv[]) {
    // 1. 参数解析 (支持 -pat 选项)
    if (argc < 3) {
        cout << "Usage: " << argv[0] << " <ori.blif> <app.blif> [options]" << endl;
        cout << "Options:" << endl;
        cout << "  <num_frames>       Number of random simulation frames (default: 100000)" << endl;
        cout << "  <poconfig>         Config file for Error Distance calculation" << endl;
        cout << "  -pat <file>        External pattern file (counter-examples)" << endl;
        return 1;
    }


    string fileOri = argv[1];
    string fileApp = argv[2];
    int idx;
    int nFrames = 100000;
    string configFile = "";
    string patternFile = "";

    for (int i = 3; i < argc; ++i) {
        string arg = argv[i];
        if (arg == "-pat") {
            if (i + 1 < argc) patternFile = argv[++i];
        } 
        else if (isdigit(arg[0])) nFrames = atoi(argv[i]);
        else configFile = argv[i];
    }

    if (!configFile.empty()) g_CalculateED = LoadPoConfig(configFile);

    // 2. ABC 初始化与网络加载
    Abc_Start();
    Abc_Frame_t* pAbc = Abc_FrameGetGlobalFrame();
    Abc_Ntk_t* pNtkOri = LoadNetwork(pAbc, fileOri);
    Abc_Ntk_t* pNtkApp = LoadNetwork(pAbc, fileApp);

    if (!pNtkOri || !pNtkApp || Abc_NtkPoNum(pNtkOri) != Abc_NtkPoNum(pNtkApp)) {
        cerr << "Error: Load failed or PO mismatch." << endl;
        Abc_Stop(); return 1;
    }

    // -----------------------------------------------------------------------------
    // [Modified] 关键修改：以 Ori 为基准对齐 App
    // -----------------------------------------------------------------------------
    
    // 1. 先对 Ori 进行标准排序 (这是 Golden 顺序)
    SortPisPosByName(pNtkOri);

    // 2. 检查并对齐 App
    // 逻辑：如果 App 的 PI 数少于 Ori，或者名字不匹配，就进行补齐
    if (Abc_NtkPiNum(pNtkApp) < Abc_NtkPiNum(pNtkOri)) {
        cout << ">> [Info] App has fewer PIs (" << Abc_NtkPiNum(pNtkApp) 
             << ") than Ori (" << Abc_NtkPiNum(pNtkOri) << "). Aligning..." << endl;
        AlignAppPisToOri(pNtkOri, pNtkApp);
    } else {
        SortPisPosByName(pNtkApp);
    }

    // 3. 二次检查 (Sanity Check)
    // 此时两个电路的 PI 应该完全一致了
    if (Abc_NtkPiNum(pNtkOri) != Abc_NtkPiNum(pNtkApp)) {
        cerr << "Error: PI alignment failed! Counts imply App has extra PIs not in Ori?" << endl;
        return 1;
    }

    // 检查名字顺序是否严格一致
    {
        Abc_Obj_t *pP1, *pP2; 
        int k;
        Abc_NtkForEachPi(pNtkOri, pP1, k) {
            pP2 = Abc_NtkPi(pNtkApp, k);
            if (strcmp(Abc_ObjName(pP1), Abc_ObjName(pP2)) != 0) {
                cerr << "Error: PI name mismatch at index " << k << endl;
                cerr << "  Ori: " << Abc_ObjName(pP1) << endl;
                cerr << "  App: " << Abc_ObjName(pP2) << endl;
                return 1;
            }
        }
    }

    // 3. 预取 PO 名字 (for ED calculation)
    int numPOs = Abc_NtkPoNum(pNtkOri);
    vector<string> poNames(numPOs);
    Abc_Obj_t* pObj; 
    Abc_NtkForEachPo(pNtkOri, pObj, idx) {
        poNames[idx] = string(Abc_ObjName(pObj));
    }

    // -----------------------------------------------------------------------------
    // [New] PO weights: load from config if exists; otherwise default 2^idx by PO name order
    // -----------------------------------------------------------------------------
    bool loaded = false;
    if (!configFile.empty()) {
        loaded = LoadPoConfig(configFile);
    }
    if (!loaded) {
        // 使用字典序默认权重：需要确保 Ori 的 PO 已按名字排好序
        // 注意：你前面已经 SortPisPosByName(pNtkOri) 了
        BuildDefaultPoWeightsBySortedPos(pNtkOri);
    }
    // 只要有权重（config 或默认），就计算 ED/RED
    g_CalculateED = true;


    // 4. 加载外部 Patterns
    // 注意：如果发生了对齐操作，Pattern 文件的宽度可能小于当前 PI 数（因为补了 Dummy）。
    // LoadPatterns 已修改为支持自动补 0。
    vector<vector<int>> externalPatterns;
    if (!patternFile.empty()) {
        externalPatterns = LoadPatterns(patternFile, Abc_NtkPiNum(pNtkOri));
    }

    // 5. Simulation 初始化
    unsigned seed = 123456789; 
    Simulator_t simOri(pNtkOri, nFrames);
    Simulator_t simApp(pNtkApp, nFrames);
    
    // 生成随机底噪
    // 因为我们已经对齐了 PI（名字和顺序都一致），
    // 相同的 Seed 会让 simOri 和 simApp 在 Index 0 (Name A) 上生成完全相同的随机数。
    simOri.Input(seed); 
    simApp.Input(seed);

    // 6. 注入外部 Pattern
    if (!externalPatterns.empty()) {
        cout << ">> Injecting " << externalPatterns.size() << " patterns..." << endl;
        simOri.InjectPatterns(externalPatterns);
        simApp.InjectPatterns(externalPatterns);
    }

    // 执行仿真
    simOri.Simulate();
    simApp.Simulate();

    cout << ">> Calculating Metrics (ER, HD, ED, MRED)..." << endl;

    // --- 指标统计变量 ---
    long long error_count = 0;
    double total_hd = 0.0;
    int max_hd = 0;
    
    // 绝对误差 (Absolute Error)
    BigFloat total_ed = 0;
    BigFloat max_ed = 0;

    // 相对误差 (Relative Error)
    BigFloat total_red = 0;   // 累加 Relative Error
    BigFloat max_red = 0;     // 最大 Relative Error
    long long valid_red_samples = 0; // 分母不为0的有效样本数

    int nBlock = simOri.GetBlockNum(); 
    int nLastBlock = simOri.GetLastBlockLen();
    
    vector<int> bitsOri(numPOs);
    vector<int> bitsApp(numPOs);

    for (int k = 0; k < nBlock; ++k) {
        int limit = (k == nBlock - 1 && nLastBlock > 0) ? nLastBlock : 64;
        
        for (int i = 0; i < limit; ++i) { 
            
            bool pattern_has_error = false;
            int current_pattern_hd = 0;
            int poIndex = 0;
            Abc_Obj_t* pPoOri;
            int j;

            Abc_NtkForEachPo(pNtkOri, pPoOri, j) {
                // 1. 获取对应的 PO 对象
                Abc_Obj_t* pPoApp = Abc_NtkPo(pNtkApp, j); // 假设已排序且对齐
                
                // 2. 获取驱动节点 (Fanin)
                Abc_Obj_t* pDriverOri = Abc_ObjFanin0(pPoOri);
                Abc_Obj_t* pDriverApp = Abc_ObjFanin0(pPoApp);
                
                // 3. 获取仿真值 (Raw Value)
                int valOri = GetBitValue(&simOri, pDriverOri->Id, k, i);
                int valApp = GetBitValue(&simApp, pDriverApp->Id, k, i);

                // 4. [FIX] 关键修正：检查 PO 边是否取反
                // Abc_ObjFaninC0(pObj) 返回 1 表示连接到 Fanin0 的边是取反的
                if (Abc_ObjFaninC0(pPoOri)) valOri ^= 1;
                if (Abc_ObjFaninC0(pPoApp)) valApp ^= 1;

                bitsOri[poIndex] = valOri;
                bitsApp[poIndex] = valApp;

                if (bitsOri[poIndex] != bitsApp[poIndex]) {
                    pattern_has_error = true;
                    current_pattern_hd++;
                }
                poIndex++;
            }

            // 1. 统计基础指标 (ER, HD)
            if (pattern_has_error) {
                error_count++;
                total_hd += current_pattern_hd;
                if (current_pattern_hd > max_hd) max_hd = current_pattern_hd;
            }

            // 2. 统计数值指标 (ED, RED)
            if (g_CalculateED) {
                BigFloat valOri = Bits_To_Real(bitsOri, poNames);
                BigFloat valApp = Bits_To_Real(bitsApp, poNames);
                BigFloat diff   = abs(valOri - valApp);

                if (pattern_has_error) {
                    total_ed += diff;
                    if (diff > max_ed)
                        max_ed = diff;
                }

                // RED: 建议只统计真正出错且 valOri != 0 的样本
                if (pattern_has_error && valOri != 0) {
                    BigFloat rel_err = diff / valOri;
                    total_red += rel_err;
                    if (rel_err > max_red)
                        max_red = rel_err;
                    valid_red_samples++;
                }
            }
        }
    }

    // 计算统计值
    double error_rate = (double)error_count / nFrames;
    double mean_hd = total_hd / nFrames;

    cout << "\n========================================" << endl;
    cout << "           Error Analysis Report        " << endl;
    cout << "========================================" << endl;
    cout << "Circuits: " << endl;
    cout << "  Original:    " << fileOri << endl;
    cout << "  Approximate: " << fileApp << endl;
    cout << "Simulation Frames: " << nFrames << endl;
    cout << "Config File:       " << (g_CalculateED ? configFile : "None (ED/RED Skipped)") << endl;
    cout << "----------------------------------------" << endl;
    
    // [设置] 全局使用固定点表示法，保留 6 位小数，自动四舍五入
    cout << fixed << setprecision(6);
    
    cout << "Error Rate (ER):          " << error_rate * 100.0 << "%" << endl;
    cout << "Mean Hamming Distance:    " << mean_hd << endl;
    cout << "Max Hamming Distance:     " << max_hd << endl;
    
    if (g_CalculateED) {
        // 大数输出：Mean ED 和 Max ED
        // 注意：大数如果保留小数位可能会很长，这里对于 ED 我们依然保持默认流或者 simple 输出
        // 但为了统一，这里也受 fixed 影响，可能会显示 .000000，这是可以接受的
        cout << "Mean Error Distance:      " << total_ed / nFrames << endl;
        cout << "Max Error Distance:       " << max_ed << endl;
        
        BigFloat mean_red = (valid_red_samples > 0) ? (total_red / valid_red_samples) : BigFloat(0);
        
        cout << "----------------------------------------" << endl;
        
        // [修改] 移除 scientific，使用 fixed 格式输出百分比
        // 这会将 5.04e-05% 显示为 0.000050%
        // 这会将 4.99e+01% 显示为 49.999999%
        cout << scientific << setprecision(12);
        cout << "Mean Relative Error:      " << mean_red * 100 << "%" << endl;
        cout << "Max Relative Error:       " << max_red * 100 << "%" << endl;
        
        cout << "Valid RED Samples:        " << valid_red_samples << " / " << nFrames << endl;
    } else {
        cout << "Error Distances:          N/A" << endl;
    }
    cout << "========================================" << endl;

    Abc_NtkDelete(pNtkOri);
    Abc_NtkDelete(pNtkApp);
    Abc_Stop();

    return 0;
}